//! The instant replay (#207): keeps the last stretch of the console's video
//! and sound, as they arrive and without re-encoding them, and saves it on
//! request as an MPEG transport stream in the recordings folder.
//!
//! The stream's path only clones each item, which copies an `Arc`, and
//! hands it to the replay's thread; when that thread falls behind, items
//! are dropped from the replay, never waited for. Each save is muxed and
//! written on a thread of its own.

use std::{
    collections::VecDeque,
    fs::File,
    io::{self, BufWriter, Write},
    path::PathBuf,
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, SyncSender, TrySendError},
    thread::{self, JoinHandle},
    time::{Duration, SystemTime},
};

use seriousx_core::{EncodedAudioPacket, EncodedVideoFrame};

use crate::{
    h264_units::{Contents, ParameterSets, contents},
    recording,
    transport_stream::{Clock, Gate, TS_CLOCK, TsMuxer},
    utc_time,
};

/// How many items wait for the replay's thread before new ones are
/// dropped: about a second of video and sound, as for the relay.
const QUEUE: usize = 128;
/// How often the replay's thread looks for a save request while no item
/// arrives.
const REQUEST_POLL: Duration = Duration::from_millis(100);

/// One item for the replay's thread, numbered within its kind.
enum Item {
    Video(EncodedVideoFrame, u64),
    Audio(EncodedAudioPacket),
}

/// What became of a request to save the replay.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SaveOutcome {
    /// Saved, in the file of this name.
    Saved(String),
    /// Nothing to save: no keyframe has arrived since the replay started.
    Empty,
    /// The last save still runs.
    Busy,
    /// No folder to save into: none set, and no Videos folder or home.
    NoFolder,
    /// The file could not be created or written, as the user is told.
    Failed(&'static str),
}

/// What the replay's thread did, logged when the replay ends.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Kept {
    frames: u64,
    frames_held_back: u64,
    sound_packets: u64,
    saves: u64,
}

/// A running replay. Dropping it stops the thread, after a save that
/// still runs.
pub(crate) struct Replay {
    queue: Option<SyncSender<Item>>,
    requests: Sender<Option<PathBuf>>,
    outcomes: Receiver<SaveOutcome>,
    thread: Option<JoinHandle<Kept>>,
    next_frame: u64,
    dropped_frames: u64,
    dropped_sound: u64,
}

impl Replay {
    /// Starts a replay that keeps at least the last `length`.
    pub(crate) fn start(length: Duration) -> io::Result<Self> {
        let (queue, items) = mpsc::sync_channel(QUEUE);
        let (requests, requested) = mpsc::channel();
        let (outcome, outcomes) = mpsc::channel();
        let buffer = Buffer::new(length);
        let thread = thread::Builder::new()
            .name("replay".to_owned())
            .spawn(move || run(buffer, &items, &requested, &outcome))?;
        Ok(Self {
            queue: Some(queue),
            requests,
            outcomes,
            thread: Some(thread),
            next_frame: 0,
            dropped_frames: 0,
            dropped_sound: 0,
        })
    }

    /// Hands a video frame to the replay; never waits.
    pub(crate) fn video(&mut self, frame: &EncodedVideoFrame) {
        let number = self.next_frame;
        self.next_frame += 1;
        if !self.hand_over(Item::Video(frame.clone(), number)) {
            self.dropped_frames += 1;
        }
    }

    /// Hands a sound packet to the replay; never waits.
    pub(crate) fn audio(&mut self, packet: &EncodedAudioPacket) {
        if !self.hand_over(Item::Audio(packet.clone())) {
            self.dropped_sound += 1;
        }
    }

    fn hand_over(&self, item: Item) -> bool {
        match self.queue.as_ref().map(|queue| queue.try_send(item)) {
            Some(Ok(())) => true,
            Some(Err(TrySendError::Full(_) | TrySendError::Disconnected(_))) | None => false,
        }
    }

    /// Asks for the replay to be saved in `folder`, or the Videos folder
    /// when none; never waits. Its outcome comes from [`Self::outcome`].
    pub(crate) fn save(&self, folder: Option<PathBuf>) {
        // The thread has gone only when the replay is being dropped.
        let _ = self.requests.send(folder);
    }

    /// The outcome of a save, once each, when one has come.
    pub(crate) fn outcome(&self) -> Option<SaveOutcome> {
        self.outcomes.try_recv().ok()
    }
}

impl Drop for Replay {
    fn drop(&mut self) {
        // Closing the queue ends the thread's loop.
        self.queue = None;
        let kept = self.thread.take().map(JoinHandle::join);
        match kept {
            Some(Ok(kept)) => tracing::info!(
                frames = kept.frames,
                frames_held_back = kept.frames_held_back,
                sound_packets = kept.sound_packets,
                saves = kept.saves,
                dropped_frames = self.dropped_frames,
                dropped_sound_packets = self.dropped_sound,
                "the instant replay ended"
            ),
            Some(Err(_)) => tracing::warn!("the replay's thread panicked"),
            None => {}
        }
    }
}

/// The replay's thread: keeps each item in `buffer` and answers each save
/// request, until the queue closes.
fn run(
    buffer: Buffer,
    items: &Receiver<Item>,
    requests: &Receiver<Option<PathBuf>>,
    outcomes: &Sender<SaveOutcome>,
) -> Kept {
    let mut keeper = Keeper::new(buffer);
    let mut saving: Option<JoinHandle<()>> = None;
    loop {
        match items.recv_timeout(REQUEST_POLL) {
            Ok(item) => keeper.keep(item),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        while let Ok(folder) = requests.try_recv() {
            // The request can overtake items still queued: a save holds
            // everything that arrived before it was asked for.
            while let Ok(item) = items.try_recv() {
                keeper.keep(item);
            }
            if saving.as_ref().is_some_and(|save| !save.is_finished()) {
                let _ = outcomes.send(SaveOutcome::Busy);
                continue;
            }
            let entries = keeper.buffer.snapshot();
            if entries.is_empty() {
                let _ = outcomes.send(SaveOutcome::Empty);
                continue;
            }
            let outcome = outcomes.clone();
            let started = thread::Builder::new()
                .name("replay-save".to_owned())
                .spawn(move || {
                    let _ = outcome.send(save(&entries, folder, SystemTime::now()));
                });
            match started {
                Ok(handle) => {
                    saving = Some(handle);
                    keeper.kept.saves += 1;
                }
                Err(error) => {
                    tracing::warn!(kind = ?error.kind(), "the replay's save could not start");
                    let _ = outcomes.send(SaveOutcome::Failed("The replay could not be saved."));
                }
            }
        }
    }
    // A save that runs finishes its file before the replay ends.
    if let Some(save) = saving {
        let _ = save.join();
    }
    keeper.kept
}

/// Times each item and keeps it in the buffer, the video from a keyframe.
struct Keeper {
    buffer: Buffer,
    kept: Kept,
    clock: Clock,
    gate: Gate,
    sets: ParameterSets,
}

impl Keeper {
    fn new(buffer: Buffer) -> Self {
        Self {
            buffer,
            kept: Kept::default(),
            clock: Clock::default(),
            gate: Gate::default(),
            sets: ParameterSets::default(),
        }
    }

    fn keep(&mut self, item: Item) {
        match item {
            Item::Video(frame, number) => {
                self.sets.see(&frame.data);
                let found = contents(&frame.data);
                if self.gate.pass(number, frame.contiguous, found.idr) {
                    let pts = self.clock.video(frame.timestamp, frame.received_at);
                    let sets = found.idr.then(|| self.sets.clone());
                    self.buffer.video(frame, found, sets, pts);
                    self.kept.frames += 1;
                } else {
                    self.kept.frames_held_back += 1;
                }
            }
            Item::Audio(packet) => {
                let pts = self.clock.audio(packet.timestamp, packet.received_at);
                if self.buffer.audio(packet, pts) {
                    self.kept.sound_packets += 1;
                }
            }
        }
    }
}

/// One kept item, with its PTS (90 kHz).
#[derive(Debug, Clone)]
enum Entry {
    Video {
        frame: EncodedVideoFrame,
        found: Contents,
        /// At a keyframe, the parameter sets seen up to it.
        sets: Option<ParameterSets>,
        pts: u64,
    },
    Audio {
        packet: EncodedAudioPacket,
        pts: u64,
    },
}

impl Entry {
    fn is_keyframe(&self) -> bool {
        matches!(self, Self::Video { found, .. } if found.idr)
    }
}

/// The kept items: from a keyframe, with no sound before it, trimmed so
/// that they hold at least the set length and no more than one keyframe's
/// interval beyond it.
#[derive(Debug)]
struct Buffer {
    entries: VecDeque<Entry>,
    /// The PTS of each kept keyframe, oldest first.
    keyframes: VecDeque<u64>,
    /// The length to keep, in 90 kHz ticks.
    length: u64,
}

impl Buffer {
    fn new(length: Duration) -> Self {
        Self {
            entries: VecDeque::new(),
            keyframes: VecDeque::new(),
            length: (length.as_millis() * u128::from(TS_CLOCK) / 1000) as u64,
        }
    }

    /// Keeps a frame that the gate let through, shown at `pts`. `sets` is
    /// given with a keyframe.
    fn video(
        &mut self,
        frame: EncodedVideoFrame,
        found: Contents,
        sets: Option<ParameterSets>,
        pts: u64,
    ) {
        if found.idr {
            self.keyframes.push_back(pts);
        } else if self.entries.is_empty() {
            // The gate lets no frame through before a keyframe.
            return;
        }
        self.entries.push_back(Entry::Video {
            frame,
            found,
            sets,
            pts,
        });
        self.trim(pts);
    }

    /// Keeps a sound packet played at `pts`, once a keyframe is kept.
    /// Gives whether it was kept.
    fn audio(&mut self, packet: EncodedAudioPacket, pts: u64) -> bool {
        if self.entries.is_empty() {
            return false;
        }
        self.entries.push_back(Entry::Audio { packet, pts });
        true
    }

    /// Drops the oldest keyframe's stretch while the next keyframe is at
    /// least the length older than `newest`.
    fn trim(&mut self, newest: u64) {
        while self
            .keyframes
            .get(1)
            .is_some_and(|&next| newest.saturating_sub(next) >= self.length)
        {
            self.entries.pop_front();
            while self
                .entries
                .front()
                .is_some_and(|entry| !entry.is_keyframe())
            {
                self.entries.pop_front();
            }
            self.keyframes.pop_front();
        }
    }

    /// The kept items, which copies only their `Arc`s.
    fn snapshot(&self) -> Vec<Entry> {
        self.entries.iter().cloned().collect()
    }
}

/// What a save wrote.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Written {
    frames: u64,
    sound_packets: u64,
    bytes: u64,
    /// From the first frame's PTS to the last one's, in 90 kHz ticks.
    span: u64,
}

/// Muxes `entries` into `out` as a transport stream.
fn write(entries: &[Entry], out: &mut impl Write) -> io::Result<Written> {
    let mut written = Written::default();
    let mut muxer = TsMuxer::default();
    let mut sets = ParameterSets::default();
    let mut first = None;
    let mut packets = Vec::new();
    for entry in entries {
        packets.clear();
        match entry {
            Entry::Video {
                frame,
                found,
                sets: kept,
                pts,
            } => {
                if let Some(kept) = kept {
                    sets.clone_from(kept);
                }
                muxer.video(&frame.data, found, &sets, *pts, &mut packets);
                written.frames += 1;
                written.span = pts.saturating_sub(*first.get_or_insert(*pts));
            }
            Entry::Audio { packet, pts } => {
                muxer.audio(&packet.data, *pts, &mut packets);
                written.sound_packets += 1;
            }
        }
        out.write_all(&packets)?;
        written.bytes += packets.len() as u64;
    }
    out.flush()?;
    Ok(written)
}

/// The name of a replay saved at `now`: `seriousx-replay-<date>-<time>.ts`
/// in UTC.
fn file_name(now: SystemTime) -> String {
    format!(
        "seriousx-replay-{}.ts",
        utc_time::stamp_utc(now).unwrap_or_default()
    )
}

/// Saves `entries` in a new file in `folder`, or the Videos folder when
/// none, named for `now`.
fn save(entries: &[Entry], folder: Option<PathBuf>, now: SystemTime) -> SaveOutcome {
    let Some(folder) = folder.or_else(recording::folder) else {
        tracing::info!("the replay was not saved: no folder");
        return SaveOutcome::NoFolder;
    };
    let name = file_name(now);
    let file = match recording::create(&folder.join(&name)) {
        Ok(file) => file,
        Err(error) => {
            // Not the path: it can hold the user's name.
            tracing::info!(kind = ?error.kind(), "a replay file was not created");
            return SaveOutcome::Failed(recording::create_failure(&error));
        }
    };
    match write_file(entries, file) {
        Ok(written) => {
            tracing::info!(
                frames = written.frames,
                sound_packets = written.sound_packets,
                bytes = written.bytes,
                seconds = written.span / TS_CLOCK,
                "a replay was saved"
            );
            SaveOutcome::Saved(name)
        }
        Err(error) => {
            tracing::warn!(kind = ?error.kind(), "the replay file could not be written");
            SaveOutcome::Failed("The file could not be written.")
        }
    }
}

fn write_file(entries: &[Entry], file: File) -> io::Result<Written> {
    write(entries, &mut BufWriter::new(file))
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        sync::Arc,
        time::{Duration, Instant},
    };

    use super::*;
    use crate::transport_stream::PACKET_SIZE;

    const KEYFRAME: [u8; 18] = [
        0, 0, 0, 1, 0x67, 0x42, 0, 0, 0, 1, 0x68, 0xce, 0, 0, 0, 1, 0x65, 0x88,
    ];
    const BARE_KEYFRAME: [u8; 7] = [0, 0, 0, 1, 0x65, 0x88, 0x84];
    const SLICE: [u8; 7] = [0, 0, 0, 1, 0x41, 0x9a, 0x02];
    /// 60 frames a second at 90 kHz.
    const FRAME_TICKS: u64 = 1_500;
    const PID_VIDEO: u16 = 0x0100;
    const PID_AUDIO: u16 = 0x0101;

    fn video(data: &[u8], timestamp: u64) -> EncodedVideoFrame {
        EncodedVideoFrame {
            data: Arc::from(data),
            timestamp,
            received_at: Instant::now(),
            contiguous: true,
        }
    }

    fn audio(timestamp: u64) -> EncodedAudioPacket {
        EncodedAudioPacket {
            data: Arc::from(&[0xfc, 0xff, 0xfe][..]),
            timestamp,
            received_at: Instant::now(),
            contiguous: true,
        }
    }

    /// A buffer of `seconds`, fed directly, as the thread feeds it after
    /// the gate and the clock.
    struct Feed {
        buffer: Buffer,
        sets: ParameterSets,
    }

    impl Feed {
        fn new(seconds: u64) -> Self {
            Self {
                buffer: Buffer::new(Duration::from_secs(seconds)),
                sets: ParameterSets::default(),
            }
        }

        fn frame(&mut self, data: &[u8], pts: u64) {
            self.sets.see(data);
            let found = contents(data);
            let sets = found.idr.then(|| self.sets.clone());
            self.buffer.video(video(data, pts), found, sets, pts);
        }

        /// `seconds` of 60 frames a second from `start`, a keyframe every
        /// `interval` seconds, and a sound packet every 20 ms.
        fn run(&mut self, start: u64, seconds: u64, interval: u64) {
            for i in 0..seconds * 60 {
                let pts = start + i * FRAME_TICKS;
                let data: &[u8] = if i % (interval * 60) == 0 {
                    &KEYFRAME
                } else {
                    &SLICE
                };
                self.frame(data, pts);
                if i % 3 == 0 {
                    self.buffer.audio(audio(0), pts);
                }
            }
        }
    }

    fn first_pts(entries: &[Entry]) -> u64 {
        match &entries[0] {
            Entry::Video { pts, .. } | Entry::Audio { pts, .. } => *pts,
        }
    }

    fn last_video_pts(entries: &[Entry]) -> u64 {
        entries
            .iter()
            .rev()
            .find_map(|entry| match entry {
                Entry::Video { pts, .. } => Some(*pts),
                Entry::Audio { .. } => None,
            })
            .unwrap()
    }

    #[test]
    fn nothing_is_kept_before_the_first_keyframe() {
        let mut feed = Feed::new(30);

        feed.frame(&SLICE, 0);
        assert!(!feed.buffer.audio(audio(0), 0));

        assert!(feed.buffer.snapshot().is_empty());
        feed.frame(&KEYFRAME, FRAME_TICKS);
        assert!(feed.buffer.audio(audio(0), FRAME_TICKS));
        assert_eq!(feed.buffer.snapshot().len(), 2);
    }

    #[test]
    fn the_buffer_keeps_at_least_its_length_from_a_keyframe() {
        let mut feed = Feed::new(30);

        feed.run(0, 120, 5);

        let entries = feed.buffer.snapshot();
        assert!(entries[0].is_keyframe(), "it starts at a keyframe");
        let span = last_video_pts(&entries) - first_pts(&entries);
        assert!(span >= 30 * TS_CLOCK, "{span}");
        assert!(span < 35 * TS_CLOCK, "{span}");
    }

    #[test]
    fn a_buffer_shorter_than_its_length_keeps_everything() {
        let mut feed = Feed::new(30);

        feed.run(0, 12, 5);

        assert_eq!(first_pts(&feed.buffer.snapshot()), 0);
    }

    #[test]
    fn the_sound_before_the_oldest_keyframe_goes_with_its_stretch() {
        let mut feed = Feed::new(10);

        feed.run(0, 60, 5);

        let entries = feed.buffer.snapshot();
        let start = first_pts(&entries);
        assert!(entries.iter().all(|entry| match entry {
            Entry::Video { pts, .. } | Entry::Audio { pts, .. } => *pts >= start,
        }));
    }

    #[test]
    fn frames_after_a_gap_are_held_back_until_a_keyframe() {
        let (queue, items) = mpsc::sync_channel(QUEUE);
        let (_requests, requested) = mpsc::channel();
        let (outcome, _outcomes) = mpsc::channel();
        let feeding = thread::spawn(move || {
            run(
                Buffer::new(Duration::from_secs(30)),
                &items,
                &requested,
                &outcome,
            )
        });

        for (number, data) in [&KEYFRAME[..], &SLICE, &SLICE, &BARE_KEYFRAME]
            .into_iter()
            .enumerate()
        {
            // Frame 1 is lost on the way.
            if number != 1 {
                let frame = video(data, number as u64 * FRAME_TICKS);
                queue.send(Item::Video(frame, number as u64)).unwrap();
            }
        }
        drop(queue);
        let kept = feeding.join().unwrap();

        assert_eq!(kept.frames, 2);
        assert_eq!(kept.frames_held_back, 1);
    }

    /// The PIDs of the packets in `stream`, in order.
    fn pids(stream: &[u8]) -> Vec<u16> {
        stream
            .chunks(PACKET_SIZE)
            .map(|packet| {
                assert_eq!(packet[0], 0x47);
                u16::from_be_bytes([packet[1], packet[2]]) & 0x1fff
            })
            .collect()
    }

    #[test]
    fn a_saved_stream_starts_with_the_tables_and_a_keyframe_with_its_sets() {
        let mut feed = Feed::new(30);
        // The parameter sets come before the keyframe, not with it.
        feed.frame(&KEYFRAME, 0);
        feed.frame(&BARE_KEYFRAME, FRAME_TICKS);
        feed.frame(&SLICE, 2 * FRAME_TICKS);
        let mut entries = feed.buffer.snapshot();
        // As though trimming had left the bare keyframe first.
        entries.remove(0);
        let mut out = Vec::new();

        let written = write(&entries, &mut out).unwrap();

        assert_eq!(written.frames, 2);
        assert_eq!(written.bytes, out.len() as u64);
        assert_eq!(&pids(&out)[..3], [0x0000, 0x1000, PID_VIDEO]);
        let sps_at = out.windows(5).position(|unit| unit == [0, 0, 0, 1, 0x67]);
        let idr_at = out.windows(5).position(|unit| unit == [0, 0, 0, 1, 0x65]);
        assert!(sps_at.unwrap() < idr_at.unwrap(), "the sets come first");
    }

    #[test]
    fn a_saved_stream_holds_every_kept_sound_packet() {
        let mut feed = Feed::new(30);
        feed.run(0, 2, 1);
        let entries = feed.buffer.snapshot();
        let kept = entries
            .iter()
            .filter(|entry| matches!(entry, Entry::Audio { .. }))
            .count();
        let mut out = Vec::new();

        let written = write(&entries, &mut out).unwrap();

        assert_eq!(written.sound_packets, kept as u64);
        let starts = out
            .chunks(PACKET_SIZE)
            .filter(|packet| {
                let pid = u16::from_be_bytes([packet[1], packet[2]]) & 0x1fff;
                pid == PID_AUDIO && packet[1] & 0x40 != 0
            })
            .count();
        assert_eq!(starts, kept, "one PES for each sound packet");
    }

    /// A new folder in the temporary folder of the system, removed after.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let path =
                std::env::temp_dir().join(format!("seriousx-replay-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir(&path).unwrap();
            Self(path)
        }

        fn only_file(&self) -> PathBuf {
            let mut files: Vec<_> = fs::read_dir(&self.0)
                .unwrap()
                .map(|entry| entry.unwrap().path())
                .collect();
            assert_eq!(files.len(), 1, "{files:?}");
            files.remove(0)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// Waits up to 5 seconds for the next outcome of `replay`.
    fn next_outcome(replay: &Replay) -> SaveOutcome {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(outcome) = replay.outcome() {
                return outcome;
            }
            assert!(Instant::now() < deadline, "no outcome came");
            thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn a_save_writes_a_new_file_in_the_folder() {
        let folder = Folder::new("save");
        let mut replay = Replay::start(Duration::from_secs(30)).unwrap();
        replay.video(&video(&KEYFRAME, 0));
        replay.audio(&audio(0));
        replay.video(&video(&SLICE, FRAME_TICKS));

        replay.save(Some(folder.0.clone()));

        let SaveOutcome::Saved(name) = next_outcome(&replay) else {
            panic!("not saved");
        };
        let file = folder.only_file();
        assert_eq!(file.file_name().unwrap().to_str(), Some(name.as_str()));
        assert!(name.starts_with("seriousx-replay-") && name.ends_with(".ts"));
        let stream = fs::read(&file).unwrap();
        assert!(pids(&stream).contains(&PID_AUDIO));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&file).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
    }

    #[test]
    fn a_save_before_any_keyframe_has_nothing_to_save() {
        let folder = Folder::new("empty");
        let mut replay = Replay::start(Duration::from_secs(30)).unwrap();
        replay.video(&video(&SLICE, 0));

        replay.save(Some(folder.0.clone()));

        assert_eq!(next_outcome(&replay), SaveOutcome::Empty);
        assert_eq!(fs::read_dir(&folder.0).unwrap().count(), 0);
    }

    #[test]
    fn a_save_while_one_runs_is_busy() {
        let folder = Folder::new("busy");
        let mut replay = Replay::start(Duration::from_secs(300)).unwrap();
        // Enough to keep the first save writing for a moment.
        let big = [&KEYFRAME[..], &[0x42; 1_000_000]].concat();
        replay.video(&video(&big, 0));
        for i in 1..20 {
            replay.video(&video(&big, i * FRAME_TICKS));
        }

        replay.save(Some(folder.0.clone()));
        replay.save(Some(folder.0.clone()));

        let outcomes = [next_outcome(&replay), next_outcome(&replay)];
        assert!(outcomes.contains(&SaveOutcome::Busy), "{outcomes:?}");
        assert!(
            outcomes
                .iter()
                .any(|outcome| matches!(outcome, SaveOutcome::Saved(_))),
            "{outcomes:?}"
        );
    }

    #[test]
    fn an_existing_file_is_refused_and_kept() {
        let folder = Folder::new("existing");
        let now = SystemTime::now();
        let path = folder.0.join(file_name(now));
        fs::write(&path, b"kept").unwrap();
        let mut feed = Feed::new(30);
        feed.frame(&KEYFRAME, 0);

        let outcome = save(&feed.buffer.snapshot(), Some(folder.0.clone()), now);

        assert_eq!(
            outcome,
            SaveOutcome::Failed("A file with that name exists.")
        );
        assert_eq!(fs::read(&path).unwrap(), b"kept");
    }

    #[test]
    fn a_missing_folder_is_named() {
        let folder = Folder::new("missing");
        let mut feed = Feed::new(30);
        feed.frame(&KEYFRAME, 0);

        let outcome = save(
            &feed.buffer.snapshot(),
            Some(folder.0.join("no-such-folder")),
            SystemTime::now(),
        );

        assert_eq!(outcome, SaveOutcome::Failed("That folder does not exist."));
    }

    #[test]
    #[ignore = "needs ffprobe on the PATH; run by hand"]
    fn ffprobe_reads_a_saved_replay() {
        let folder = Folder::new("ffprobe");
        let frames = crate::transport_stream::fixture::frames();
        let start = Instant::now();
        let mut feed = Feed::new(30);
        // 3 s of the fixture's frames at 60 a second, the first of every
        // 10 a keyframe, with a 20 ms sound packet every 20 ms.
        for i in 0..180_u64 {
            let pts = i * FRAME_TICKS;
            feed.frame(&frames[(i % 10) as usize], pts);
            if i % 3 == 0 {
                let packet = EncodedAudioPacket {
                    data: Arc::from(&[0xfc][..]),
                    timestamp: i / 3 * 960,
                    received_at: start,
                    contiguous: true,
                };
                feed.buffer.audio(packet, pts);
            }
        }

        let outcome = save(
            &feed.buffer.snapshot(),
            Some(folder.0.clone()),
            SystemTime::now(),
        );

        assert!(matches!(outcome, SaveOutcome::Saved(_)), "{outcome:?}");
        let output = std::process::Command::new("ffprobe")
            .args(["-v", "error", "-of", "csv", "-show_entries"])
            .arg("stream=codec_name,width,height,sample_rate,channels:format=duration")
            .arg(folder.only_file())
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(stdout.contains("stream,h264,64,64"), "{stdout}");
        assert!(stdout.contains("stream,opus,48000,2"), "{stdout}");
        let duration: f64 = stdout
            .lines()
            .find_map(|line| line.strip_prefix("format,"))
            .unwrap()
            .parse()
            .unwrap();
        assert!((2.9..=3.1).contains(&duration), "{duration}");
    }
}
