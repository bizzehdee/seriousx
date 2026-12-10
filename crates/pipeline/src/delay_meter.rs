use std::time::{Duration, Instant};

/// How long the meter collects before it gives a summary.
const PERIOD: Duration = Duration::from_secs(1);

/// The delay of one stage over a period.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StageDelay {
    pub mean: Duration,
    pub max: Duration,
}

/// The delays of the frames shown in one period.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DelaySummary {
    pub frames: u32,
    pub period: Duration,
    /// From the frame's last packet to the decoder's picture.
    pub decode: StageDelay,
    /// From the decoder's picture to the renderer's hand-over to the display.
    pub present: StageDelay,
    /// The two together.
    pub total: StageDelay,
}

impl DelaySummary {
    pub fn frames_per_second(&self) -> f64 {
        f64::from(self.frames) / self.period.as_secs_f64()
    }

    /// The lines of the overlay.
    pub fn lines(&self) -> Vec<String> {
        let row = |name: &str, stage: StageDelay| {
            format!(
                "{name:<8}{:>6.1} {:>6.1} ms",
                millis(stage.mean),
                millis(stage.max)
            )
        };
        vec![
            format!("{:<8}{:>6} {:>6}", "delay", "mean", "max"),
            row("decode", self.decode),
            row("present", self.present),
            row("total", self.total),
            format!("{:.0} frames per second", self.frames_per_second()),
        ]
    }
}

fn millis(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

/// Measures the delay of each stage of the frames that are shown, the same
/// way for every decoder and renderer.
#[derive(Debug, Default)]
pub struct DelayMeter {
    started: Option<Instant>,
    frames: u32,
    decode: Totals,
    present: Totals,
    total: Totals,
}

#[derive(Debug, Default)]
struct Totals {
    sum: Duration,
    max: Duration,
}

impl Totals {
    fn add(&mut self, delay: Duration) {
        self.sum += delay;
        self.max = self.max.max(delay);
    }

    fn stage(&self, frames: u32) -> StageDelay {
        StageDelay {
            mean: self.sum / frames.max(1),
            max: self.max,
        }
    }
}

impl DelayMeter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds one shown frame. Gives a summary when a period has passed since
    /// the first frame of the period, and starts the next period.
    pub fn record(
        &mut self,
        received_at: Instant,
        decoded_at: Instant,
        presented_at: Instant,
    ) -> Option<DelaySummary> {
        let started = *self.started.get_or_insert(presented_at);
        self.frames += 1;
        self.decode
            .add(decoded_at.saturating_duration_since(received_at));
        self.present
            .add(presented_at.saturating_duration_since(decoded_at));
        self.total
            .add(presented_at.saturating_duration_since(received_at));

        let period = presented_at.saturating_duration_since(started);
        if period < PERIOD {
            return None;
        }
        let summary = DelaySummary {
            frames: self.frames,
            period,
            decode: self.decode.stage(self.frames),
            present: self.present.stage(self.frames),
            total: self.total.stage(self.frames),
        };
        *self = Self::default();
        Some(summary)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: Duration = Duration::from_millis(1);

    /// Records frames 10 ms apart, each decoded `decode` after arrival and
    /// presented `present` after that, and returns the last result.
    fn run(
        meter: &mut DelayMeter,
        start: Instant,
        frames: u32,
        delays: &[(u64, u64)],
    ) -> Option<DelaySummary> {
        let mut last = None;
        for index in 0..frames {
            let (decode, present) = delays[index as usize % delays.len()];
            let received = start + MS * 10 * index;
            let decoded = received + MS * decode as u32;
            last = meter.record(received, decoded, decoded + MS * present as u32);
        }
        last
    }

    #[test]
    fn no_summary_comes_before_a_second_has_passed() {
        let mut meter = DelayMeter::new();

        assert_eq!(run(&mut meter, Instant::now(), 100, &[(2, 1)]), None);
    }

    #[test]
    fn a_summary_gives_the_mean_and_the_largest_delay_of_each_stage() {
        let mut meter = DelayMeter::new();

        let summary = run(&mut meter, Instant::now(), 101, &[(2, 1), (4, 3)]).unwrap();

        assert_eq!(summary.frames, 101);
        assert_eq!(summary.period, MS * 1000);
        assert_eq!(summary.decode.max, MS * 4);
        assert_eq!(summary.present.max, MS * 3);
        assert_eq!(summary.total.max, MS * 7);
        // 51 frames of (2, 1) and 50 of (4, 3).
        assert_eq!(summary.decode.mean, (MS * 2 * 51 + MS * 4 * 50) / 101);
        assert_eq!(summary.total.mean, (MS * 3 * 51 + MS * 7 * 50) / 101);
    }

    #[test]
    fn the_next_period_starts_afresh() {
        let mut meter = DelayMeter::new();
        let start = Instant::now();
        run(&mut meter, start, 101, &[(9, 9)]).unwrap();

        let next = run(&mut meter, start + MS * 2000, 101, &[(1, 1)]).unwrap();

        assert_eq!(next.decode.max, MS);
        assert_eq!(next.frames, 101);
    }

    #[test]
    fn the_lines_give_each_stage_and_the_rate() {
        let summary = DelaySummary {
            frames: 60,
            period: Duration::from_secs(1),
            decode: StageDelay {
                mean: Duration::from_micros(1400),
                max: Duration::from_micros(2100),
            },
            present: StageDelay {
                mean: Duration::from_micros(300),
                max: Duration::from_micros(900),
            },
            total: StageDelay {
                mean: Duration::from_micros(1700),
                max: Duration::from_micros(2800),
            },
        };

        assert_eq!(
            summary.lines(),
            [
                "delay     mean    max",
                "decode     1.4    2.1 ms",
                "present    0.3    0.9 ms",
                "total      1.7    2.8 ms",
                "60 frames per second",
            ]
        );
    }
}
