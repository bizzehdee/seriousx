//! A thread that only notices when it was not run on time (B21, step 2).
//!
//! It sleeps 1 ms at a time and warns when a wake comes much later. Its own
//! work is nothing, so a late wake means the system did not run it: when it
//! is late at the same moments as the stream's slow steps, the machine or
//! the whole process stalled, not the stream's own work.

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use seriousx_core::SLOW_PRESENT_STEP;

/// How long the watch sleeps between looks at the clock.
const TICK: Duration = Duration::from_millis(1);

/// The running watch. It stops when dropped.
pub(crate) struct StallWatch {
    stop: Arc<AtomicBool>,
}

impl StallWatch {
    /// Starts the watch. Gives `None`, after a warning, when the system
    /// refuses the thread: the stream runs without it.
    pub(crate) fn start() -> Option<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = Arc::clone(&stop);
        let started = thread::Builder::new()
            .name("stall watch".to_owned())
            .spawn(move || watch(&stopped));
        match started {
            Ok(_) => Some(Self { stop }),
            Err(error) => {
                tracing::warn!(%error, "the stall watch did not start");
                None
            }
        }
    }
}

impl Drop for StallWatch {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn watch(stop: &AtomicBool) {
    let mut last = Instant::now();
    while !stop.load(Ordering::Relaxed) {
        thread::sleep(TICK);
        let now = Instant::now();
        if let Some(late) = stall(now - last) {
            tracing::warn!(
                ms = late.as_secs_f64() * 1000.0,
                "the client was not run for a while"
            );
        }
        last = now;
    }
}

/// The time between two wakes, when it is long enough to be a stall.
fn stall(between: Duration) -> Option<Duration> {
    (between > SLOW_PRESENT_STEP).then_some(between)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wake_a_frame_late_is_a_stall_and_a_tick_is_not() {
        assert_eq!(stall(TICK), None);
        assert_eq!(stall(SLOW_PRESENT_STEP), None);
        let late = SLOW_PRESENT_STEP + Duration::from_millis(1);
        assert_eq!(stall(late), Some(late));
    }

    #[test]
    fn the_watch_stops_when_dropped() {
        let watch = StallWatch::start().expect("a thread can start");
        let stop = Arc::clone(&watch.stop);

        drop(watch);

        assert!(stop.load(Ordering::Relaxed));
    }
}
