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

use seriousx_process_figures::ThreadTime;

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
    processor: Processor,
    most_memory: Option<u64>,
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
            processor: Processor::default(),
            most_memory: None,
        }
    }

    /// Notes a frame shown at `presented`, and the GPU times that have come
    /// back. Every [`SAMPLE_EVERY`] from the first frame, samples the
    /// threads and the memory, and gives what to log.
    pub(crate) fn frame(
        &mut self,
        (received, decoded, presented): (Instant, Instant, Instant),
        gpu_times: Vec<Duration>,
    ) -> Option<Sample> {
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
        let mut gpu = std::mem::take(&mut self.recent_gpu);
        gpu.sort_unstable();
        Some(Sample {
            shares,
            memory,
            gpu_median: gpu.get(gpu.len().saturating_sub(1) / 2).copied(),
            gpu_max: gpu.last().copied(),
        })
    }

    /// The session's figures.
    pub(crate) fn summary(&self) -> Summary {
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
            processor: self.processor.session_shares(),
            sampled: self.processor.sampled,
            most_memory: self.most_memory,
            start_up: self
                .started
                .zip(self.first_frame)
                .map(|(started, first)| first.saturating_duration_since(started)),
        }
    }

    /// Writes the session's summary to `out` and logs it.
    pub(crate) fn report(&self, out: &mut impl Write) -> io::Result<()> {
        let summary = self.summary();
        tracing::info!("{summary}");
        writeln!(out, "{summary}")
    }
}

/// What one sample gives the log.
pub(crate) struct Sample {
    /// Each thread name's share of one core, the largest first.
    pub(crate) shares: Vec<(String, f64)>,
    pub(crate) memory: Option<u64>,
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

/// Durations counted in buckets of a fixed step, and one bucket above a
/// limit, with the largest kept exactly. A percentile is the upper edge of
/// its bucket: no delay of that rank is longer.
struct Spread {
    step: Duration,
    counts: Vec<u64>,
    above: u64,
    count: u64,
    max: Duration,
}

impl Spread {
    fn new(step: Duration, limit: Duration) -> Self {
        let buckets = (limit.as_nanos() / step.as_nanos()) as usize;
        Self {
            step,
            counts: vec![0; buckets],
            above: 0,
            count: 0,
            max: Duration::ZERO,
        }
    }

    fn add(&mut self, time: Duration) {
        let bucket = (time.as_nanos() / self.step.as_nanos()) as usize;
        match self.counts.get_mut(bucket) {
            Some(count) => *count += 1,
            None => self.above += 1,
        }
        self.count += 1;
        self.max = self.max.max(time);
    }

    /// The delay at or below which `fraction` of all fall, by nearest rank.
    fn percentile(&self, fraction: f64) -> Option<Duration> {
        if self.count == 0 {
            return None;
        }
        let rank = ((fraction * self.count as f64).ceil() as u64).clamp(1, self.count);
        let mut seen = 0;
        for (bucket, count) in self.counts.iter().enumerate() {
            seen += count;
            if seen >= rank {
                let edge = self.step * (bucket as u32 + 1);
                return Some(edge.min(self.max));
            }
        }
        // In the bucket above the limit: only the largest is known.
        Some(self.max)
    }

    fn figures(&self) -> Option<SpreadFigures> {
        Some(SpreadFigures {
            median: self.percentile(0.5)?,
            p95: self.percentile(0.95)?,
            p99: self.percentile(0.99)?,
            max: self.max,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SpreadFigures {
    median: Duration,
    p95: Duration,
    p99: Duration,
    max: Duration,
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
    processor: Vec<(String, f64)>,
    sampled: Duration,
    most_memory: Option<u64>,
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
    fn the_percentiles_are_the_upper_edges_of_their_buckets() {
        let mut spread = Spread::new(STAGE_STEP, STAGE_LIMIT);
        for micros in 1..=100 {
            spread.add(Duration::from_micros(micros * 100));
        }

        let figures = spread.figures().unwrap();

        // The 50th of 0.1 ms to 10 ms is 5 ms, in the bucket that ends at 5.05.
        assert_eq!(figures.median, Duration::from_micros(5_050));
        assert_eq!(figures.p95, Duration::from_micros(9_550));
        assert_eq!(figures.p99, Duration::from_micros(9_950));
        assert_eq!(figures.max, ms(10));
    }

    #[test]
    fn a_percentile_is_never_above_the_largest() {
        let mut spread = Spread::new(STAGE_STEP, STAGE_LIMIT);
        spread.add(Duration::from_micros(1_010));

        assert_eq!(spread.percentile(0.5), Some(Duration::from_micros(1_010)));
    }

    #[test]
    fn delays_above_the_limit_give_the_largest() {
        let mut spread = Spread::new(STAGE_STEP, STAGE_LIMIT);
        for _ in 0..90 {
            spread.add(ms(2));
        }
        for extra in 0..10 {
            spread.add(ms(300 + extra));
        }

        let figures = spread.figures().unwrap();

        assert_eq!(figures.median, Duration::from_micros(2_050));
        assert_eq!(figures.p95, ms(309));
        assert_eq!(figures.max, ms(309));
    }

    #[test]
    fn an_empty_spread_has_no_figures() {
        assert_eq!(Spread::new(GPU_STEP, GPU_LIMIT).figures(), None);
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
            processor: vec![("seriousx draw".to_owned(), 0.25), ("".to_owned(), 0.05)],
            sampled: Duration::from_secs(10),
            most_memory: Some(300 * 1024 * 1024),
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
             Processor, as a share of one core over 10 s: 30% in all; seriousx draw 25.0%, (unnamed) 5.0%.\n\
             Resident memory, the most seen: 300 MB.\n\
             From the client's start to its first picture: 4.21 s."
        );
    }
}
