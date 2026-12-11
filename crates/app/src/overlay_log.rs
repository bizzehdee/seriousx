//! The latency overlay's figures in the log (T142): every [`LOG_EVERY`],
//! the figures of the overlay's summaries over that time, so that a run with
//! `--verbose` keeps them whether the overlay is shown or not.

use std::time::{Duration, Instant};

use seriousx_pipeline::{DelaySummary, StageDelay};

/// How often the figures are logged. Five seconds keeps a long session's
/// log small (720 lines an hour), and each line keeps the worst delay of its
/// five seconds, so a hitch of one frame still shows.
pub(crate) const LOG_EVERY: Duration = Duration::from_secs(5);

/// The figures of one logged stretch.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Figures {
    pub(crate) frames_per_second: f64,
    /// The mean over every frame, and the largest delay of any frame.
    pub(crate) decode: StageDelay,
    pub(crate) present: StageDelay,
    pub(crate) total: StageDelay,
    /// The mean bitrate in bits per second, when one was measured.
    pub(crate) bits_per_second: Option<f64>,
    /// The size of the last picture shown.
    pub(crate) resolution: (u32, u32),
}

/// Gathers the overlay's summaries until [`LOG_EVERY`] has passed.
#[derive(Debug, Default)]
pub(crate) struct OverlayLog {
    started: Option<Instant>,
    frames: u32,
    period: Duration,
    decode: Sums,
    present: Sums,
    total: Sums,
    bits: f64,
    bits_period: Duration,
}

#[derive(Debug, Default)]
struct Sums {
    weighted: Duration,
    max: Duration,
}

impl Sums {
    fn add(&mut self, stage: StageDelay, frames: u32) {
        self.weighted += stage.mean * frames;
        self.max = self.max.max(stage.max);
    }

    fn stage(&self, frames: u32) -> StageDelay {
        StageDelay {
            mean: self.weighted / frames.max(1),
            max: self.max,
        }
    }
}

impl OverlayLog {
    /// Adds one summary of the overlay, given at `now`, with the bitrate of
    /// its period and the size of the last picture. Gives the figures to log
    /// when [`LOG_EVERY`] has passed since the first summary of the
    /// stretch, and starts the next.
    pub(crate) fn add(
        &mut self,
        summary: &DelaySummary,
        bits_per_second: Option<f64>,
        resolution: (u32, u32),
        now: Instant,
    ) -> Option<Figures> {
        let started = *self
            .started
            .get_or_insert(now.checked_sub(summary.period).unwrap_or(now));
        self.frames += summary.frames;
        self.period += summary.period;
        self.decode.add(summary.decode, summary.frames);
        self.present.add(summary.present, summary.frames);
        self.total.add(summary.total, summary.frames);
        if let Some(bits) = bits_per_second {
            self.bits += bits * summary.period.as_secs_f64();
            self.bits_period += summary.period;
        }
        if now.saturating_duration_since(started) < LOG_EVERY {
            return None;
        }
        let figures = Figures {
            frames_per_second: f64::from(self.frames) / self.period.as_secs_f64().max(f64::EPSILON),
            decode: self.decode.stage(self.frames),
            present: self.present.stage(self.frames),
            total: self.total.stage(self.frames),
            bits_per_second: (!self.bits_period.is_zero())
                .then(|| self.bits / self.bits_period.as_secs_f64()),
            resolution,
        };
        *self = Self::default();
        Some(figures)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: Duration = Duration::from_millis(1);

    fn summary(frames: u32, decode: (u64, u64)) -> DelaySummary {
        let stage = |(mean, max): (u64, u64)| StageDelay {
            mean: MS * mean as u32,
            max: MS * max as u32,
        };
        DelaySummary {
            frames,
            period: Duration::from_secs(1),
            decode: stage(decode),
            present: stage((1, 2)),
            total: stage((decode.0 + 1, decode.1 + 2)),
        }
    }

    #[test]
    fn nothing_is_logged_before_five_seconds() {
        let start = Instant::now();
        let mut log = OverlayLog::default();

        for second in 1..5 {
            let now = start + Duration::from_secs(second);
            assert_eq!(log.add(&summary(60, (2, 3)), None, (1920, 1080), now), None);
        }
    }

    #[test]
    fn the_figures_keep_the_mean_and_the_worst_delay_of_five_seconds() {
        let start = Instant::now();
        let mut log = OverlayLog::default();
        let mut figures = None;

        for second in 1..=5 {
            // One hitch of 40 ms in the third second.
            let decode = if second == 3 { (4, 40) } else { (2, 3) };
            let now = start + Duration::from_secs(second);
            figures = log.add(
                &summary(60, decode),
                Some(10_000_000.0 + second as f64),
                (2560, 1440),
                now,
            );
        }
        let figures = figures.expect("logged after five seconds");

        assert_eq!(figures.frames_per_second, 60.0);
        assert_eq!(figures.decode.max, MS * 40);
        assert_eq!(figures.decode.mean, (MS * 2 * 240 + MS * 4 * 60) / 300);
        assert_eq!(figures.present.max, MS * 2);
        assert!((figures.bits_per_second.unwrap() - 10_000_003.0).abs() < 0.001);
        assert_eq!(figures.resolution, (2560, 1440));
    }

    #[test]
    fn the_next_stretch_starts_afresh() {
        let start = Instant::now();
        let mut log = OverlayLog::default();
        for second in 1..=5 {
            log.add(
                &summary(60, (9, 50)),
                None,
                (1920, 1080),
                start + Duration::from_secs(second),
            );
        }

        let mut next = None;
        for second in 6..=10 {
            next = log.add(
                &summary(30, (1, 2)),
                None,
                (1280, 720),
                start + Duration::from_secs(second),
            );
        }
        let next = next.expect("logged after five more seconds");

        assert_eq!(next.decode.max, MS * 2);
        assert_eq!(next.frames_per_second, 30.0);
        assert_eq!(next.bits_per_second, None);
    }
}
