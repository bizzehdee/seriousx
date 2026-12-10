//! Recording from the stream view: writes the console's video to a file
//! that the user names, from the first keyframe on, in Annex B form as
//! `seriousx record` writes it.

#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;
use std::{
    fs::{File, OpenOptions},
    io::{self, BufWriter, Write},
    path::{Path, PathBuf},
    time::{Instant, SystemTime},
};

use crate::{recording_badge, user_dirs, utc_time};

/// A recording file can hold what the console shows, so on Unix only its
/// user can read it, as with the message captures.
#[cfg(unix)]
const FILE_MODE: u32 = 0o600;

/// The H.264 NAL unit types that the recorder needs.
const NAL_IDR: u8 = 5;
const NAL_SPS: u8 = 7;
const NAL_PPS: u8 = 8;

/// The four-byte start code written before a parameter set.
const START_CODE: [u8; 4] = [0, 0, 0, 1];

/// The NAL units of an Annex B frame, each without its start code.
fn nal_units(data: &[u8]) -> impl Iterator<Item = &[u8]> {
    let starts: Vec<usize> = (0..data.len().saturating_sub(2))
        .filter(|&i| data[i] == 0 && data[i + 1] == 0 && data[i + 2] == 1)
        .map(|i| i + 3)
        .collect();
    let ends: Vec<usize> = starts
        .iter()
        .skip(1)
        .map(|&next| {
            // The zero before a four-byte start code is not the unit's.
            let end = next - 3;
            if end > 0 && data[end - 1] == 0 {
                end - 1
            } else {
                end
            }
        })
        .chain(std::iter::once(data.len()))
        .collect();
    starts
        .into_iter()
        .zip(ends)
        .filter(|(start, end)| start < end)
        .map(move |(start, end)| &data[start..end])
}

fn nal_type(unit: &[u8]) -> u8 {
    unit[0] & 0x1f
}

/// The last sequence and picture parameter sets of the stream.
#[derive(Debug, Default)]
pub(crate) struct ParameterSets {
    sps: Option<Vec<u8>>,
    pps: Option<Vec<u8>>,
}

impl ParameterSets {
    /// Keeps the parameter sets that `frame` holds.
    pub(crate) fn see(&mut self, frame: &[u8]) {
        for unit in nal_units(frame) {
            match nal_type(unit) {
                NAL_SPS => self.sps = Some(unit.to_vec()),
                NAL_PPS => self.pps = Some(unit.to_vec()),
                _ => {}
            }
        }
    }
}

/// What a frame holds that decides where a recording can start.
#[derive(Debug, Default, PartialEq, Eq)]
struct Contents {
    idr: bool,
    sps: bool,
    pps: bool,
}

fn contents(frame: &[u8]) -> Contents {
    nal_units(frame).fold(Contents::default(), |mut found, unit| {
        match nal_type(unit) {
            NAL_IDR => found.idr = true,
            NAL_SPS => found.sps = true,
            NAL_PPS => found.pps = true,
            _ => {}
        }
        found
    })
}

/// Why a recording file could not be created, as the stream bar says it.
pub(crate) fn create_failure(error: &io::Error) -> &'static str {
    match error.kind() {
        io::ErrorKind::AlreadyExists => "A file with that name exists.",
        io::ErrorKind::NotFound => "That folder does not exist.",
        io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem => {
            "That folder cannot be written to."
        }
        _ => "The file could not be created.",
    }
}

/// The folder for recordings: the Videos folder, or home.
pub(crate) fn folder() -> Option<PathBuf> {
    user_dirs::user_videos_dir(
        |name| std::env::var_os(name),
        |path| std::fs::read_to_string(path).ok(),
        Path::is_dir,
    )
}

/// The name that the field starts with: `seriousx-<date>-<time>.h264` in
/// UTC, in `folder`.
pub(crate) fn default_name(folder: Option<&Path>, now: SystemTime) -> String {
    let file = format!(
        "seriousx-{}.h264",
        utc_time::stamp_utc(now).unwrap_or_default()
    );
    folder.map_or_else(
        || file.clone(),
        |folder| folder.join(&file).display().to_string(),
    )
}

/// The path of the name `typed`: as typed when absolute, otherwise inside
/// `folder`.
pub(crate) fn path_of(typed: &str, folder: Option<&Path>) -> Result<PathBuf, &'static str> {
    if typed.trim().is_empty() {
        return Err("Name a file.");
    }
    let typed = Path::new(typed);
    if typed.is_absolute() {
        return Ok(typed.to_owned());
    }
    folder
        .map(|folder| folder.join(typed))
        .ok_or("Name the file with its whole path.")
}

/// Creates the file at `path`, which must not exist.
pub(crate) fn create(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    options.mode(FILE_MODE);
    options.open(path)
}

/// One recording in progress.
pub(crate) struct Recording<W: Write = BufWriter<File>> {
    out: W,
    /// When the first frame was written; none before the first keyframe.
    first: Option<Instant>,
    pub(crate) frames: u64,
    pub(crate) bytes: u64,
}

impl Recording {
    /// Starts a recording into `file`.
    pub(crate) fn new(file: File) -> Self {
        Self::into(BufWriter::new(file))
    }
}

impl<W: Write> Recording<W> {
    fn into(out: W) -> Self {
        Self {
            out,
            first: None,
            frames: 0,
            bytes: 0,
        }
    }

    /// Whether the recording waits for a keyframe to start.
    pub(crate) fn waiting(&self) -> bool {
        self.first.is_none()
    }

    /// When the first frame was written.
    pub(crate) fn first(&self) -> Option<Instant> {
        self.first
    }

    /// Writes `frame`, received at `now`, if the recording has started or
    /// `frame` holds a keyframe. Before a keyframe that lacks them, writes
    /// the parameter sets in `sets`.
    pub(crate) fn take(
        &mut self,
        frame: &[u8],
        sets: &ParameterSets,
        now: Instant,
    ) -> io::Result<()> {
        if self.first.is_none() {
            let found = contents(frame);
            if !found.idr {
                return Ok(());
            }
            let missing = [(found.sps, &sets.sps), (found.pps, &sets.pps)];
            for set in missing
                .iter()
                .filter(|(held, _)| !held)
                .filter_map(|(_, set)| set.as_deref())
            {
                self.write(&START_CODE)?;
                self.write(set)?;
            }
            self.first = Some(now);
        }
        self.write(frame)?;
        self.frames += 1;
        Ok(())
    }

    fn write(&mut self, data: &[u8]) -> io::Result<()> {
        self.out.write_all(data)?;
        self.bytes += data.len() as u64;
        Ok(())
    }

    /// Ends the recording, writing what is buffered.
    pub(crate) fn finish(mut self) -> io::Result<()> {
        self.out.flush()
    }
}

/// The recording of a session's video, started and stopped from the
/// stream bar, and the stream's parameter sets for its start.
#[derive(Default)]
pub(crate) struct Recorder {
    recording: Option<Recording>,
    sets: ParameterSets,
    /// When a recording stopped because a write failed.
    failed_at: Option<Instant>,
}

impl Recorder {
    /// Whether a recording runs.
    pub(crate) fn is_recording(&self) -> bool {
        self.recording.is_some()
    }

    /// Starts a recording into the file named `typed`, inside `folder`
    /// unless absolute. Gives why not, as the stream bar says it.
    pub(crate) fn start(&mut self, typed: &str, folder: Option<&Path>) -> Result<(), &'static str> {
        let path = path_of(typed, folder)?;
        let file = create(&path).map_err(|error| {
            // Not the path: it can hold the user's name.
            tracing::info!(kind = ?error.kind(), "a recording file was not created");
            create_failure(&error)
        })?;
        tracing::info!("a recording started");
        self.recording = Some(Recording::new(file));
        self.failed_at = None;
        Ok(())
    }

    /// Takes a frame that arrived at `now`. Gives whether the recording
    /// waits for a keyframe.
    pub(crate) fn take(&mut self, frame: &[u8], now: Instant) -> bool {
        self.sets.see(frame);
        let Some(recording) = &mut self.recording else {
            return false;
        };
        match recording.take(frame, &self.sets, now) {
            Ok(()) => recording.waiting(),
            Err(error) => {
                tracing::warn!(
                    kind = ?error.kind(),
                    frames = recording.frames,
                    bytes = recording.bytes,
                    "the recording stopped: the file could not be written"
                );
                self.recording = None;
                self.failed_at = Some(now);
                false
            }
        }
    }

    /// Stops the recording, if one runs, and writes what is buffered.
    pub(crate) fn stop(&mut self) {
        let Some(recording) = self.recording.take() else {
            return;
        };
        let (frames, bytes) = (recording.frames, recording.bytes);
        match recording.finish() {
            Ok(()) => tracing::info!(frames, bytes, "the recording ended"),
            Err(error) => tracing::warn!(
                kind = ?error.kind(),
                frames,
                "the end of the recording could not be written"
            ),
        }
    }

    /// The badge's text at `now`: the recording's time, or the note of a
    /// recording that failed a short time ago.
    pub(crate) fn badge(&self, now: Instant) -> Option<String> {
        if let Some(recording) = &self.recording {
            return Some(recording_badge::text(recording.first(), now));
        }
        self.failed_at
            .filter(|failed| now.saturating_duration_since(*failed) < recording_badge::NOTE_FOR)
            .map(|_| recording_badge::STOPPED.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, path::PathBuf};

    use super::*;

    const SPS: [u8; 3] = [0x67, 0x42, 0x00];
    const PPS: [u8; 2] = [0x68, 0xce];
    const IDR: [u8; 3] = [0x65, 0x88, 0x84];
    const SLICE: [u8; 3] = [0x41, 0x9a, 0x02];

    /// An Annex B frame of `units`, with four-byte start codes.
    fn frame(units: &[&[u8]]) -> Vec<u8> {
        units
            .iter()
            .flat_map(|unit| START_CODE.iter().chain(unit.iter()).copied())
            .collect()
    }

    fn sets() -> ParameterSets {
        let mut sets = ParameterSets::default();
        sets.see(&frame(&[&SPS, &PPS]));
        sets
    }

    #[test]
    fn a_frame_is_split_at_three_and_four_byte_start_codes() {
        let data = [
            0, 0, 0, 1, 0x67, 0x42, 0, 0, 1, 0x68, 0xce, 0, 0, 0, 1, 0x65, 0x88,
        ];

        let units: Vec<&[u8]> = nal_units(&data).collect();

        assert_eq!(units, [&[0x67, 0x42][..], &[0x68, 0xce], &[0x65, 0x88]]);
    }

    #[test]
    fn a_frame_with_an_idr_slice_is_a_keyframe() {
        assert!(contents(&frame(&[&SPS, &PPS, &IDR])).idr);
        assert!(!contents(&frame(&[&SLICE])).idr);
    }

    #[test]
    fn nothing_is_written_before_a_keyframe() {
        let mut recording = Recording::into(Vec::new());

        recording
            .take(&frame(&[&SLICE]), &sets(), Instant::now())
            .unwrap();

        assert!(recording.out.is_empty());
        assert!(recording.waiting());
        assert_eq!(recording.frames, 0);
    }

    #[test]
    fn a_keyframe_without_parameter_sets_is_written_after_the_last_ones_seen() {
        let mut recording = Recording::into(Vec::new());
        let keyframe = frame(&[&IDR]);

        recording.take(&keyframe, &sets(), Instant::now()).unwrap();
        recording
            .take(&frame(&[&SLICE]), &sets(), Instant::now())
            .unwrap();

        assert_eq!(recording.out, frame(&[&SPS, &PPS, &IDR, &SLICE]));
        assert_eq!(recording.frames, 2);
        assert_eq!(recording.bytes, recording.out.len() as u64);
    }

    #[test]
    fn a_keyframe_with_parameter_sets_is_written_as_it_is() {
        let mut recording = Recording::into(Vec::new());
        let keyframe = frame(&[&SPS, &PPS, &IDR]);

        recording.take(&keyframe, &sets(), Instant::now()).unwrap();

        assert_eq!(recording.out, keyframe);
    }

    /// A path in the temporary folder of the system that does not exist.
    struct NewPath(PathBuf);

    impl NewPath {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir()
                .join(format!("seriousx-recording-{}-{name}", std::process::id()));
            let _ = fs::remove_file(&path);
            Self(path)
        }
    }

    impl Drop for NewPath {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }

    #[test]
    fn an_existing_file_is_refused_and_kept() {
        let path = NewPath::new("existing.h264");
        fs::write(&path.0, b"kept").unwrap();

        let error = create(&path.0).unwrap_err();

        assert_eq!(create_failure(&error), "A file with that name exists.");
        assert_eq!(fs::read(&path.0).unwrap(), b"kept");
    }

    #[test]
    fn a_recording_is_written_to_a_new_file() {
        let path = NewPath::new("new.h264");
        let mut recording = Recording::new(create(&path.0).unwrap());
        let keyframe = frame(&[&SPS, &PPS, &IDR]);

        recording.take(&keyframe, &sets(), Instant::now()).unwrap();
        recording.finish().unwrap();

        assert_eq!(fs::read(&path.0).unwrap(), keyframe);
    }

    #[cfg(unix)]
    #[test]
    fn only_the_user_can_read_a_recording() {
        use std::os::unix::fs::PermissionsExt;
        let path = NewPath::new("mode.h264");

        create(&path.0).unwrap();

        let mode = fs::metadata(&path.0).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, FILE_MODE);
    }

    #[test]
    fn a_missing_folder_is_named() {
        let path = NewPath::new("no-such-folder").0.join("recording.h264");

        let error = create(&path).unwrap_err();

        assert_eq!(create_failure(&error), "That folder does not exist.");
    }

    #[test]
    fn each_failure_has_its_line() {
        let line = |kind| create_failure(&io::Error::from(kind));

        assert_eq!(
            line(io::ErrorKind::PermissionDenied),
            "That folder cannot be written to."
        );
        assert_eq!(line(io::ErrorKind::Other), "The file could not be created.");
    }

    #[test]
    fn the_default_name_is_dated_in_the_folder() {
        let now = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_796_906_096);
        let folder = std::env::temp_dir();

        assert_eq!(
            default_name(Some(&folder), now),
            folder
                .join("seriousx-20261210-123456.h264")
                .display()
                .to_string()
        );
        assert_eq!(default_name(None, now), "seriousx-20261210-123456.h264");
    }

    #[test]
    fn a_relative_name_is_put_in_the_folder_and_an_absolute_one_is_kept() {
        let folder = std::env::temp_dir();
        let absolute = folder.join("elsewhere.h264");

        assert_eq!(
            path_of("clip.h264", Some(&folder)),
            Ok(folder.join("clip.h264"))
        );
        assert_eq!(path_of(&absolute.display().to_string(), None), Ok(absolute));
    }

    #[test]
    fn an_empty_name_or_a_relative_one_without_a_folder_is_refused() {
        assert_eq!(path_of("  ", None), Err("Name a file."));
        assert_eq!(
            path_of("clip.h264", None),
            Err("Name the file with its whole path.")
        );
    }

    #[test]
    fn a_recorder_writes_from_the_keyframe_until_it_is_stopped() {
        let path = NewPath::new("recorder.h264");
        let folder = path.0.parent().unwrap().to_owned();
        let name = path.0.file_name().unwrap().to_str().unwrap().to_owned();
        let mut recorder = Recorder::default();
        let now = Instant::now();
        recorder.take(&frame(&[&SPS, &PPS]), now);

        recorder.start(&name, Some(&folder)).unwrap();
        assert!(recorder.take(&frame(&[&SLICE]), now));
        assert_eq!(recorder.badge(now).as_deref(), Some("● REC 00:00"));
        assert!(!recorder.take(&frame(&[&IDR]), now));
        recorder.stop();

        assert!(!recorder.is_recording());
        assert_eq!(recorder.badge(now), None);
        assert_eq!(fs::read(&path.0).unwrap(), frame(&[&SPS, &PPS, &IDR]));
    }

    #[test]
    fn a_recorder_refuses_an_existing_file() {
        let path = NewPath::new("recorder-existing.h264");
        fs::write(&path.0, b"kept").unwrap();
        let mut recorder = Recorder::default();

        let refused = recorder.start(&path.0.display().to_string(), None);

        assert_eq!(refused, Err("A file with that name exists."));
        assert!(!recorder.is_recording());
        assert_eq!(fs::read(&path.0).unwrap(), b"kept");
    }
}
