//! The sound path's figures while measuring (T156). They are kept beside
//! the playout, under its lock, so that the output's callback takes no
//! other lock; every `Spread` is made before the stream plays, so the
//! callback allocates nothing for them.

use std::time::Duration;

use seriousx_core::{Spread, SpreadFigures};

use crate::SAMPLE_RATE;

/// Waits and work, in steps of 1 µs up to 20 ms.
const WORK_STEP: Duration = Duration::from_micros(1);
const WORK_LIMIT: Duration = Duration::from_millis(20);
/// The device's buffer and latency, in steps of 0.05 ms up to 500 ms.
const DEVICE_STEP: Duration = Duration::from_micros(50);
const DEVICE_LIMIT: Duration = Duration::from_millis(500);
/// The playout's level, in steps of 0.1 ms up to 250 ms, above its 200 ms
/// cap.
const LEVEL_STEP: Duration = Duration::from_micros(100);
const LEVEL_LIMIT: Duration = Duration::from_millis(250);

/// What one call of the output's callback saw.
pub(crate) struct Callback {
    /// How long it waited for the lock.
    pub(crate) wait: Duration,
    /// How long the call before it took, from taking the lock to its end.
    pub(crate) previous_work: Option<Duration>,
    /// The frames the device asked for.
    pub(crate) frames: usize,
    /// From the call to the predicted playing of its first sample, when
    /// the system gives both instants.
    pub(crate) latency: Option<Duration>,
    /// Samples for each channel waiting before the call filled the buffer,
    /// while the sound was playing. Before the first sound, and while the
    /// playout waits to start again, none: those calls would show an empty
    /// buffer that is not the sound running dry.
    pub(crate) level: Option<usize>,
}

/// The figures being gathered.
pub(crate) struct SoundMeasure {
    callback_wait: Spread,
    callback_work: Spread,
    push_wait: Spread,
    device_buffer: Spread,
    latency: Spread,
    level: Spread,
}

impl SoundMeasure {
    pub(crate) fn new() -> Self {
        Self {
            callback_wait: Spread::new(WORK_STEP, WORK_LIMIT),
            callback_work: Spread::new(WORK_STEP, WORK_LIMIT),
            push_wait: Spread::new(WORK_STEP, WORK_LIMIT),
            device_buffer: Spread::new(DEVICE_STEP, DEVICE_LIMIT),
            latency: Spread::new(DEVICE_STEP, DEVICE_LIMIT),
            level: Spread::new(LEVEL_STEP, LEVEL_LIMIT),
        }
    }

    /// Notes one call of the callback. Allocates nothing.
    pub(crate) fn callback(&mut self, call: &Callback) {
        self.callback_wait.add(call.wait);
        if let Some(work) = call.previous_work {
            self.callback_work.add(work);
        }
        self.device_buffer.add(frames_time(call.frames));
        if let Some(latency) = call.latency {
            self.latency.add(latency);
        }
        if let Some(level) = call.level {
            self.level.add(frames_time(level));
        }
    }

    /// Notes how long a push waited for the lock.
    pub(crate) fn push(&mut self, wait: Duration) {
        self.push_wait.add(wait);
    }

    pub(crate) fn figures(&self) -> SoundFigures {
        SoundFigures {
            callback_wait: self.callback_wait.figures(),
            callback_work: self.callback_work.figures(),
            push_wait: self.push_wait.figures(),
            device_buffer: self.device_buffer.figures(),
            latency: self.latency.figures(),
            level: LevelFigures::of(&self.level),
        }
    }
}

/// The time that `frames` samples for each channel take to play.
fn frames_time(frames: usize) -> Duration {
    Duration::from_secs_f64(frames as f64 / f64::from(SAMPLE_RATE))
}

/// The sound path's figures of one session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SoundFigures {
    /// The output's callback waiting for the playout's lock.
    pub callback_wait: Option<SpreadFigures>,
    /// The callback's work once it holds the lock, to its end.
    pub callback_work: Option<SpreadFigures>,
    /// A push of decoded samples waiting for the lock.
    pub push_wait: Option<SpreadFigures>,
    /// The device's buffer: the time of the frames each call asks for.
    pub device_buffer: Option<SpreadFigures>,
    /// From a call to the predicted playing of its first sample.
    pub latency: Option<SpreadFigures>,
    /// The sound waiting in the playout as each call begins, while it plays.
    pub level: Option<LevelFigures>,
}

/// The low end of the playout's level, which tells how close it came to
/// running dry, and its median.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LevelFigures {
    pub lowest: Duration,
    pub p1: Duration,
    pub p5: Duration,
    pub median: Duration,
}

impl LevelFigures {
    fn of(spread: &Spread) -> Option<Self> {
        Some(Self {
            lowest: spread.percentile(0.0)?,
            p1: spread.percentile(0.01)?,
            p5: spread.percentile(0.05)?,
            median: spread.percentile(0.5)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_call_is_noted_in_each_figure() {
        let mut measure = SoundMeasure::new();

        measure.callback(&Callback {
            wait: Duration::from_micros(3),
            previous_work: None,
            frames: 480,
            latency: Some(Duration::from_millis(20)),
            level: Some(1920),
        });
        measure.callback(&Callback {
            wait: Duration::from_micros(5),
            previous_work: Some(Duration::from_micros(40)),
            frames: 480,
            latency: None,
            level: Some(960),
        });
        measure.callback(&Callback {
            wait: Duration::from_micros(1),
            previous_work: None,
            frames: 480,
            latency: None,
            level: None,
        });
        measure.push(Duration::from_micros(2));

        let figures = measure.figures();
        assert_eq!(figures.callback_wait.unwrap().max, Duration::from_micros(5));
        assert_eq!(
            figures.callback_work.unwrap().median,
            Duration::from_micros(40)
        );
        assert_eq!(figures.push_wait.unwrap().median, Duration::from_micros(2));
        assert_eq!(
            figures.device_buffer.unwrap().max,
            Duration::from_millis(10)
        );
        assert_eq!(figures.latency.unwrap().max, Duration::from_millis(20));
        // Each level is the upper edge of its 0.1 ms step.
        let level = figures.level.unwrap();
        assert_eq!(level.lowest, Duration::from_micros(20_100));
        assert_eq!(level.median, Duration::from_micros(20_100));
    }

    #[test]
    fn nothing_noted_gives_no_figures() {
        let figures = SoundMeasure::new().figures();

        assert_eq!(figures.callback_wait, None);
        assert_eq!(figures.level, None);
    }
}
