//! The figures of `seriousx play --measure` (T153), the baseline of the
//! optimisation pass: the spread of each stage's delay over a session, the
//! GPU time of each frame, the processor use of each thread, the resident
//! memory, and the time from the client's start to its first picture.

use std::{
    collections::HashMap,
    fmt,
    io::{self, Write},
    sync::Mutex,
    time::{Duration, Instant},
};

use seriousx_audio::{PlayoutStats, SAMPLE_RATE, SoundFigures};
use seriousx_core::{RendererMeasures, Spread, SpreadFigures};
use seriousx_process_figures::ThreadTime;
use seriousx_transport::SocketFigures;

/// How often the processor use and the memory are sampled, and the GPU
/// time logged.
const SAMPLE_EVERY: Duration = Duration::from_secs(5);
/// The step of a stage delay's spread, and the delay above which all fall
/// in one bucket.
const STAGE_STEP: Duration = Duration::from_micros(50);
const STAGE_LIMIT: Duration = Duration::from_millis(250);
/// The same for the GPU time of a frame, which is far shorter.
const GPU_STEP: Duration = Duration::from_micros(10);
const GPU_LIMIT: Duration = Duration::from_millis(50);
/// The same for the steps of the present stage (T155).
const STEP_STEP: Duration = Duration::from_micros(5);
const STEP_LIMIT: Duration = Duration::from_millis(100);
/// The same for when the GPU finishes a frame (T155).
const DONE_STEP: Duration = Duration::from_micros(10);
const DONE_LIMIT: Duration = Duration::from_millis(250);
/// Decoding a sound packet, in steps of 1 µs up to 20 ms (T156).
const SOUND_STEP: Duration = Duration::from_micros(1);
const SOUND_LIMIT: Duration = Duration::from_millis(20);
/// The present stage's steps, in the order the summary gives them.
const STEP_NAMES: [&str; 6] = [
    "Running the UI",
    "Notifying the window",
    "Acquiring the surface's texture",
    "Uploading the picture",
    "Drawing and submitting",
    "Presenting",
];
/// The share of one core below which a thread is left out of the summary.
const SHOWN_SHARE: f64 = 0.001;

/// When the client started, until the first measured session takes it.
static STARTED: Mutex<Option<Instant>> = Mutex::new(None);

/// Notes the client's start. Called first in `main`.
pub fn note_start() {
    if let Ok(mut started) = STARTED.lock() {
        started.get_or_insert_with(Instant::now);
    }
}

/// The client's start, once: a later session's first picture is not the
/// client's.
fn take_start() -> Option<Instant> {
    STARTED.lock().ok().and_then(|mut started| started.take())
}

/// Gathers one session's figures.
pub(crate) struct PerformanceMeter {
    started: Option<Instant>,
    first_frame: Option<Instant>,
    last_frame: Option<Instant>,
    frames: u64,
    decode: Spread,
    present: Spread,
    total: Spread,
    gpu: Spread,
    /// The GPU times since the last sample, for the log.
    recent_gpu: Vec<Duration>,
    /// The present stage's steps, as [`STEP_NAMES`] names them (T155).
    steps: [Spread; 6],
    /// When the GPU finished each frame: after its present, and after its
    /// last packet (T155).
    done_after_present: Spread,
    done_after_received: Spread,
    /// Decoding each sound packet (T156).
    sound_decode: Spread,
    processor: Processor,
    most_memory: Option<u64>,
    most_gpu_memory: Option<u64>,
}

/// The sound path's figures, as the output gives them (T156).
pub(crate) struct SoundReport {
    pub(crate) figures: SoundFigures,
    pub(crate) stats: PlayoutStats,
}

/// What is known of one frame shown, for [`PerformanceMeter::frame`].
pub(crate) struct FrameFigures {
    /// When its last packet arrived, when it was decoded, and when its
    /// present returned.
    pub(crate) instants: (Instant, Instant, Instant),
    /// Running the UI and notifying the window, before the renderer.
    pub(crate) ui: Duration,
    pub(crate) notify: Duration,
    /// What the renderer measured since the last frame.
    pub(crate) renderer: RendererMeasures,
}

impl PerformanceMeter {
    pub(crate) fn new() -> Self {
        Self {
            started: take_start(),
            first_frame: None,
            last_frame: None,
            frames: 0,
            decode: Spread::new(STAGE_STEP, STAGE_LIMIT),
            present: Spread::new(STAGE_STEP, STAGE_LIMIT),
            total: Spread::new(STAGE_STEP, STAGE_LIMIT),
            gpu: Spread::new(GPU_STEP, GPU_LIMIT),
            recent_gpu: Vec::new(),
            steps: std::array::from_fn(|_| Spread::new(STEP_STEP, STEP_LIMIT)),
            done_after_present: Spread::new(DONE_STEP, DONE_LIMIT),
            done_after_received: Spread::new(DONE_STEP, DONE_LIMIT),
            sound_decode: Spread::new(SOUND_STEP, SOUND_LIMIT),
            processor: Processor::default(),
            most_memory: None,
            most_gpu_memory: None,
        }
    }

    /// Notes a frame shown, and what the renderer measured. Every
    /// [`SAMPLE_EVERY`] from the first frame, samples the threads, the
    /// memory and the GPU memory, which `gpu_memory` reads, and gives what
    /// to log.
    pub(crate) fn frame(
        &mut self,
        figures: FrameFigures,
        gpu_memory: impl FnOnce() -> Option<u64>,
    ) -> Option<Sample> {
        let FrameFigures {
            instants: (received, decoded, presented),
            ui,
            notify,
            renderer,
        } = figures;
        self.steps[0].add(ui);
        self.steps[1].add(notify);
        for steps in renderer.steps {
            self.steps[2].add(steps.acquire);
            if let Some(upload) = steps.upload {
                self.steps[3].add(upload);
            }
            self.steps[4].add(steps.draw);
            self.steps[5].add(steps.present);
        }
        for done in renderer.gpu_done {
            self.done_after_present.add(done.after_present);
            self.done_after_received.add(done.after_received);
        }
        let gpu_times = renderer.gpu;
        self.first_frame.get_or_insert(presented);
        self.last_frame = Some(presented);
        self.frames += 1;
        self.decode.add(decoded.saturating_duration_since(received));
        self.present
            .add(presented.saturating_duration_since(decoded));
        self.total
            .add(presented.saturating_duration_since(received));
        for time in gpu_times {
            self.gpu.add(time);
            self.recent_gpu.push(time);
        }
        if !self.processor.due(presented) {
            return None;
        }
        let shares = self
            .processor
            .sample(presented, seriousx_process_figures::threads())?;
        let memory = seriousx_process_figures::resident_memory();
        self.most_memory = self.most_memory.max(memory);
        let gpu_memory = gpu_memory();
        self.most_gpu_memory = self.most_gpu_memory.max(gpu_memory);
        let mut gpu = std::mem::take(&mut self.recent_gpu);
        gpu.sort_unstable();
        Some(Sample {
            shares,
            memory,
            gpu_memory,
            gpu_median: gpu.get(gpu.len().saturating_sub(1) / 2).copied(),
            gpu_max: gpu.last().copied(),
        })
    }

    /// Notes how long a sound packet took to decode.
    pub(crate) fn sound_decoded(&mut self, took: Duration) {
        self.sound_decode.add(took);
    }

    /// The session's figures, with the transport's `socket` figures and
    /// the sound output's.
    pub(crate) fn summary(
        &self,
        socket: Option<SocketFigures>,
        sound: Option<SoundReport>,
    ) -> Summary {
        let seconds = match (self.first_frame, self.last_frame) {
            (Some(first), Some(last)) => last.duration_since(first).as_secs_f64(),
            _ => 0.0,
        };
        Summary {
            frames: self.frames,
            seconds,
            decode: self.decode.figures(),
            present: self.present.figures(),
            total: self.total.figures(),
            gpu: self.gpu.figures(),
            steps: self.steps.each_ref().map(Spread::figures),
            gpu_done: (
                self.done_after_present.figures(),
                self.done_after_received.figures(),
            ),
            socket,
            sound: sound.map(|sound| SoundSummary {
                decode: self.sound_decode.figures(),
                figures: sound.figures,
                stats: sound.stats,
            }),
            processor: self.processor.session_shares(),
            sampled: self.processor.sampled,
            most_memory: self.most_memory,
            most_gpu_memory: self.most_gpu_memory,
            start_up: self
                .started
                .zip(self.first_frame)
                .map(|(started, first)| first.saturating_duration_since(started)),
        }
    }

    /// Writes the session's summary, with the transport's `socket`
    /// figures and the sound output's, to `out` and logs it.
    pub(crate) fn report(
        &self,
        socket: Option<SocketFigures>,
        sound: Option<SoundReport>,
        out: &mut impl Write,
    ) -> io::Result<()> {
        let summary = self.summary(socket, sound);
        tracing::info!("{summary}");
        writeln!(out, "{summary}")
    }
}

/// What one sample gives the log.
pub(crate) struct Sample {
    /// Each thread name's share of one core, the largest first.
    pub(crate) shares: Vec<(String, f64)>,
    pub(crate) memory: Option<u64>,
    pub(crate) gpu_memory: Option<u64>,
    pub(crate) gpu_median: Option<Duration>,
    pub(crate) gpu_max: Option<Duration>,
}

impl Sample {
    /// Logs the sample, with `--verbose`.
    pub(crate) fn log(&self) {
        let ms = |time: Option<Duration>| {
            time.map(|time| (time.as_secs_f64() * 100_000.0).round() / 100.0)
        };
        tracing::debug!(
            processor = %shares_text(&self.shares, 8),
            processor_total = format_args!("{:.0}%", total_share(&self.shares) * 100.0),
            memory_mb = self.memory.map(megabytes),
            gpu_memory_mb = self.gpu_memory.map(megabytes),
            gpu_median_ms = ms(self.gpu_median),
            gpu_max_ms = ms(self.gpu_max),
            "performance figures"
        );
    }
}

/// The processor time of each thread between samples.
#[derive(Default)]
struct Processor {
    last: Option<(Instant, HashMap<u64, ThreadTime>)>,
    /// Each name's time over the sampled stretches, and their length.
    session: HashMap<String, Duration>,
    sampled: Duration,
}

impl Processor {
    /// Whether a sample is due at `now`; the first is taken at once.
    fn due(&self, now: Instant) -> bool {
        self.last
            .as_ref()
            .is_none_or(|(at, _)| now.saturating_duration_since(*at) >= SAMPLE_EVERY)
    }

    /// Takes `threads` as the sample at `now`. Gives each name's share of
    /// one core since the last sample; none for the first.
    fn sample(&mut self, now: Instant, threads: Vec<ThreadTime>) -> Option<Vec<(String, f64)>> {
        let threads: HashMap<u64, ThreadTime> = threads
            .into_iter()
            .map(|thread| (thread.id, thread))
            .collect();
        let last = self.last.replace((now, threads));
        let (before_at, before) = last?;
        let (_, after) = self.last.as_ref()?;
        let wall = now.saturating_duration_since(before_at);
        let used = used_by_name(&before, after);
        for (name, time) in &used {
            *self.session.entry(name.clone()).or_default() += *time;
        }
        self.sampled += wall;
        Some(shares(used, wall))
    }

    fn session_shares(&self) -> Vec<(String, f64)> {
        shares(self.session.clone(), self.sampled)
    }
}

/// The processor time each thread name used between two samples. A thread
/// that started between them counts from zero; one that ended is not seen.
fn used_by_name(
    before: &HashMap<u64, ThreadTime>,
    after: &HashMap<u64, ThreadTime>,
) -> HashMap<String, Duration> {
    let mut used: HashMap<String, Duration> = HashMap::new();
    for (id, thread) in after {
        let earlier = before
            .get(id)
            .filter(|earlier| earlier.name == thread.name)
            .map_or(Duration::ZERO, |earlier| earlier.time);
        *used.entry(thread.name.clone()).or_default() += thread.time.saturating_sub(earlier);
    }
    used
}

/// Each name's time as a share of one core over `wall`, the largest first.
fn shares(used: HashMap<String, Duration>, wall: Duration) -> Vec<(String, f64)> {
    if wall.is_zero() {
        return Vec::new();
    }
    let mut shares: Vec<(String, f64)> = used
        .into_iter()
        .map(|(name, time)| (name, time.as_secs_f64() / wall.as_secs_f64()))
        .collect();
    shares.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    shares
}

fn total_share(shares: &[(String, f64)]) -> f64 {
    shares.iter().map(|(_, share)| share).sum()
}

/// The first `most` names and their shares, as percentages.
fn shares_text(shares: &[(String, f64)], most: usize) -> String {
    shares
        .iter()
        .filter(|(_, share)| *share >= SHOWN_SHARE)
        .take(most)
        .map(|(name, share)| {
            let name = if name.is_empty() { "(unnamed)" } else { name };
            format!("{name} {:.1}%", share * 100.0)
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn megabytes(bytes: u64) -> u64 {
    bytes / (1024 * 1024)
}

/// One session's figures.
pub(crate) struct Summary {
    frames: u64,
    /// From the first frame shown to the last.
    seconds: f64,
    decode: Option<SpreadFigures>,
    present: Option<SpreadFigures>,
    total: Option<SpreadFigures>,
    gpu: Option<SpreadFigures>,
    /// As [`STEP_NAMES`] names them.
    steps: [Option<SpreadFigures>; 6],
    /// After the present, and after the last packet.
    gpu_done: (Option<SpreadFigures>, Option<SpreadFigures>),
    socket: Option<SocketFigures>,
    sound: Option<SoundSummary>,
    processor: Vec<(String, f64)>,
    sampled: Duration,
    most_memory: Option<u64>,
    most_gpu_memory: Option<u64>,
    start_up: Option<Duration>,
}

impl fmt::Display for Summary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let per_second = if self.seconds > 0.0 {
            self.frames.saturating_sub(1) as f64 / self.seconds
        } else {
            0.0
        };
        writeln!(
            f,
            "Performance over {:.1} s: {} frames shown, {per_second:.1} a second.",
            self.seconds, self.frames
        )?;
        writeln!(
            f,
            "Each frame, in ms: median, 95th percentile, 99th percentile, maximum."
        )?;
        for (stage, figures) in [
            ("Decode", self.decode),
            ("Present", self.present),
            ("Total", self.total),
            ("GPU drawing", self.gpu),
        ] {
            match figures {
                Some(figures) => writeln!(
                    f,
                    "  {stage}: {}, {}, {}, {}.",
                    milliseconds(figures.median),
                    milliseconds(figures.p95),
                    milliseconds(figures.p99),
                    milliseconds(figures.max)
                )?,
                None => writeln!(f, "  {stage}: not measured.")?,
            }
        }
        writeln!(
            f,
            "The present stage's steps, in µs: median, 95th percentile, 99th percentile, maximum."
        )?;
        for (name, figures) in STEP_NAMES.iter().zip(&self.steps) {
            match figures {
                Some(figures) => writeln!(f, "  {name}: {}.", microseconds(figures))?,
                None => writeln!(f, "  {name}: none.")?,
            }
        }
        writeln!(
            f,
            "The GPU finishing each frame, in ms: median, 95th percentile, 99th percentile, maximum."
        )?;
        for (name, figures) in [
            ("After its present", self.gpu_done.0),
            ("After its last packet", self.gpu_done.1),
        ] {
            match figures {
                Some(figures) => writeln!(
                    f,
                    "  {name}: {}, {}, {}, {}.",
                    milliseconds(figures.median),
                    milliseconds(figures.p95),
                    milliseconds(figures.p99),
                    milliseconds(figures.max)
                )?,
                None => writeln!(f, "  {name}: not measured.")?,
            }
        }
        write_socket(f, self.socket.as_ref())?;
        write_sound(f, self.sound.as_ref())?;
        if self.processor.is_empty() {
            writeln!(f, "Processor: not measured.")?;
        } else {
            writeln!(
                f,
                "Processor, as a share of one core over {:.0} s: {:.0}% in all; {}.",
                self.sampled.as_secs_f64(),
                total_share(&self.processor) * 100.0,
                shares_text(&self.processor, usize::MAX)
            )?;
        }
        match self.most_memory {
            Some(bytes) => writeln!(
                f,
                "Resident memory, the most seen: {} MB.",
                megabytes(bytes)
            )?,
            None => writeln!(f, "Resident memory: not measured.")?,
        }
        match self.most_gpu_memory {
            Some(bytes) => writeln!(
                f,
                "GPU memory held by the renderer's device, the most seen: {} MB.",
                megabytes(bytes)
            )?,
            None => writeln!(f, "GPU memory: not reported.")?,
        }
        match self.start_up {
            Some(time) => write!(
                f,
                "From the client's start to its first picture: {:.2} s.",
                time.as_secs_f64()
            ),
            None => write!(
                f,
                "From the client's start to its first picture: not this session."
            ),
        }
    }
}

/// The socket's lines of the summary (T154).
fn write_socket(f: &mut fmt::Formatter<'_>, socket: Option<&SocketFigures>) -> fmt::Result {
    let Some(socket) = socket else {
        return writeln!(f, "Socket: not measured.");
    };
    writeln!(
        f,
        "Socket, in µs: median, 95th percentile, 99th percentile, maximum."
    )?;
    match socket.unread {
        Some(unread) => writeln!(
            f,
            "  Unread between two reads: {}; {:.1}% of the time.",
            microseconds(&unread),
            socket.unread_share * 100.0
        )?,
        None => writeln!(f, "  Unread between two reads: not measured.")?,
    }
    match socket.handling {
        Some(handling) => writeln!(f, "  Handling a packet: {}.", microseconds(&handling))?,
        None => writeln!(f, "  Handling a packet: not measured.")?,
    }
    match socket.receive_buffer {
        Some(bytes) => writeln!(f, "Socket receive buffer: {bytes} bytes."),
        None => writeln!(f, "Socket receive buffer: not read."),
    }
}

/// The sound's figures of one session (T156).
struct SoundSummary {
    decode: Option<SpreadFigures>,
    figures: SoundFigures,
    stats: PlayoutStats,
}

/// The sound's lines of the summary (T156).
fn write_sound(f: &mut fmt::Formatter<'_>, sound: Option<&SoundSummary>) -> fmt::Result {
    let Some(sound) = sound else {
        return writeln!(f, "Sound: not measured.");
    };
    let line = |f: &mut fmt::Formatter<'_>,
                name: &str,
                figures: Option<SpreadFigures>,
                text: fn(&SpreadFigures) -> String| match figures {
        Some(figures) => writeln!(f, "  {name}: {}.", text(&figures)),
        None => writeln!(f, "  {name}: not measured."),
    };
    let figures = &sound.figures;
    writeln!(
        f,
        "Sound, in µs: median, 95th percentile, 99th percentile, maximum."
    )?;
    line(f, "Decoding a packet", sound.decode, microseconds)?;
    line(
        f,
        "A push waiting for the lock",
        figures.push_wait,
        microseconds,
    )?;
    line(
        f,
        "The output waiting for the lock",
        figures.callback_wait,
        microseconds,
    )?;
    line(f, "The output's work", figures.callback_work, microseconds)?;
    writeln!(
        f,
        "The sound output, in ms: median, 95th percentile, 99th percentile, maximum."
    )?;
    line(
        f,
        "The device's buffer",
        figures.device_buffer,
        spread_milliseconds,
    )?;
    line(
        f,
        "The output's latency",
        figures.latency,
        spread_milliseconds,
    )?;
    match figures.level {
        Some(level) => writeln!(
            f,
            "Sound waiting to play while it plays, in ms: lowest {}, 1st percentile {}, 5th percentile {}, median {}.",
            milliseconds(level.lowest),
            milliseconds(level.p1),
            milliseconds(level.p5),
            milliseconds(level.median)
        )?,
        None => writeln!(f, "Sound waiting to play: not measured.")?,
    }
    let stats = &sound.stats;
    writeln!(
        f,
        "Sound: {} underruns, {:.1} ms dropped, {} catch-ups.",
        stats.underruns,
        stats.dropped as f64 * 1000.0 / f64::from(SAMPLE_RATE),
        stats.catch_ups
    )
}

/// A spread's four figures in milliseconds, to two decimals.
fn spread_milliseconds(figures: &SpreadFigures) -> String {
    [figures.median, figures.p95, figures.p99, figures.max]
        .map(milliseconds)
        .join(", ")
}

/// A spread's four figures in whole microseconds.
fn microseconds(figures: &SpreadFigures) -> String {
    [figures.median, figures.p95, figures.p99, figures.max]
        .map(|time| time.as_micros().to_string())
        .join(", ")
}

/// `time` in milliseconds, to two decimals.
fn milliseconds(time: Duration) -> String {
    format!("{:.2}", time.as_secs_f64() * 1000.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(milliseconds: u64) -> Duration {
        Duration::from_millis(milliseconds)
    }

    fn thread(id: u64, name: &str, time: Duration) -> ThreadTime {
        ThreadTime {
            id,
            name: name.to_owned(),
            time,
        }
    }

    #[test]
    fn the_share_is_the_time_used_over_the_time_passed() {
        let mut processor = Processor::default();
        let at = Instant::now();

        let first = processor.sample(
            at,
            vec![thread(1, "draw", ms(100)), thread(2, "worker", ms(0))],
        );
        let second = processor.sample(
            at + ms(1000),
            vec![
                thread(1, "draw", ms(350)),
                thread(2, "worker", ms(100)),
                thread(3, "worker", ms(100)),
            ],
        );

        assert_eq!(first, None);
        let second = second.unwrap();
        assert_eq!(second[0].0, "draw");
        assert!((second[0].1 - 0.25).abs() < 1e-9);
        assert_eq!(second[1].0, "worker");
        assert!((second[1].1 - 0.2).abs() < 1e-9);
    }

    #[test]
    fn a_thread_that_ends_between_samples_is_not_counted() {
        let mut processor = Processor::default();
        let at = Instant::now();

        processor.sample(
            at,
            vec![thread(1, "draw", ms(100)), thread(2, "gone", ms(900))],
        );
        let shares = processor
            .sample(at + ms(1000), vec![thread(1, "draw", ms(200))])
            .unwrap();

        assert_eq!(shares.len(), 1);
        assert!((shares[0].1 - 0.1).abs() < 1e-9);
    }

    #[test]
    fn a_reused_thread_id_with_a_new_name_counts_from_zero() {
        let before = HashMap::from([(7, thread(7, "old", ms(500)))]);
        let after = HashMap::from([(7, thread(7, "new", ms(40)))]);

        assert_eq!(
            used_by_name(&before, &after),
            HashMap::from([("new".to_owned(), ms(40))])
        );
    }

    #[test]
    fn a_sample_is_due_at_once_then_every_five_seconds() {
        let mut processor = Processor::default();
        let at = Instant::now();

        assert!(processor.due(at));
        processor.sample(at, Vec::new());
        assert!(!processor.due(at + ms(4999)));
        assert!(processor.due(at + ms(5000)));
    }

    #[test]
    fn the_summary_reads_as_text() {
        let mut spread = Spread::new(STAGE_STEP, STAGE_LIMIT);
        spread.add(ms(4));
        let summary = Summary {
            frames: 601,
            seconds: 10.0,
            decode: spread.figures(),
            present: None,
            total: spread.figures(),
            gpu: None,
            steps: [spread.figures(), None, None, None, None, None],
            gpu_done: (spread.figures(), None),
            socket: Some(SocketFigures {
                unread: Some(SpreadFigures {
                    median: Duration::from_micros(310),
                    p95: Duration::from_micros(450),
                    p99: Duration::from_micros(600),
                    max: Duration::from_micros(7_800),
                }),
                unread_share: 0.123,
                handling: None,
                receive_buffer: Some(212_992),
            }),
            sound: Some(SoundSummary {
                decode: Some(SpreadFigures {
                    median: Duration::from_micros(95),
                    p95: Duration::from_micros(140),
                    p99: Duration::from_micros(180),
                    max: Duration::from_micros(900),
                }),
                figures: SoundFigures {
                    callback_wait: None,
                    callback_work: spread.figures(),
                    push_wait: None,
                    device_buffer: spread.figures(),
                    latency: None,
                    level: Some(seriousx_audio::LevelFigures {
                        lowest: ms(21),
                        p1: ms(30),
                        p5: ms(35),
                        median: ms(40),
                    }),
                },
                stats: PlayoutStats {
                    level: 1920.0,
                    reserve: 1920,
                    rate: 1.0,
                    underruns: 1,
                    dropped: 4800,
                    catch_ups: 2,
                },
            }),
            processor: vec![("seriousx draw".to_owned(), 0.25), ("".to_owned(), 0.05)],
            sampled: Duration::from_secs(10),
            most_memory: Some(300 * 1024 * 1024),
            most_gpu_memory: None,
            start_up: Some(Duration::from_millis(4_210)),
        };

        assert_eq!(
            summary.to_string(),
            "Performance over 10.0 s: 601 frames shown, 60.0 a second.\n\
             Each frame, in ms: median, 95th percentile, 99th percentile, maximum.\n  \
             Decode: 4.00, 4.00, 4.00, 4.00.\n  \
             Present: not measured.\n  \
             Total: 4.00, 4.00, 4.00, 4.00.\n  \
             GPU drawing: not measured.\n\
             The present stage's steps, in µs: median, 95th percentile, 99th percentile, maximum.\n  \
             Running the UI: 4000, 4000, 4000, 4000.\n  \
             Notifying the window: none.\n  \
             Acquiring the surface's texture: none.\n  \
             Uploading the picture: none.\n  \
             Drawing and submitting: none.\n  \
             Presenting: none.\n\
             The GPU finishing each frame, in ms: median, 95th percentile, 99th percentile, maximum.\n  \
             After its present: 4.00, 4.00, 4.00, 4.00.\n  \
             After its last packet: not measured.\n\
             Socket, in µs: median, 95th percentile, 99th percentile, maximum.\n  \
             Unread between two reads: 310, 450, 600, 7800; 12.3% of the time.\n  \
             Handling a packet: not measured.\n\
             Socket receive buffer: 212992 bytes.\n\
             Sound, in µs: median, 95th percentile, 99th percentile, maximum.\n  \
             Decoding a packet: 95, 140, 180, 900.\n  \
             A push waiting for the lock: not measured.\n  \
             The output waiting for the lock: not measured.\n  \
             The output's work: 4000, 4000, 4000, 4000.\n\
             The sound output, in ms: median, 95th percentile, 99th percentile, maximum.\n  \
             The device's buffer: 4.00, 4.00, 4.00, 4.00.\n  \
             The output's latency: not measured.\n\
             Sound waiting to play while it plays, in ms: lowest 21.00, 1st percentile 30.00, 5th percentile 35.00, median 40.00.\n\
             Sound: 1 underruns, 100.0 ms dropped, 2 catch-ups.\n\
             Processor, as a share of one core over 10 s: 30% in all; seriousx draw 25.0%, (unnamed) 5.0%.\n\
             Resident memory, the most seen: 300 MB.\n\
             GPU memory: not reported.\n\
             From the client's start to its first picture: 4.21 s."
        );
    }
}
