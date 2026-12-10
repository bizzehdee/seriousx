use std::time::{Duration, Instant};

/// When the next frame is due, at a fixed rate.
#[derive(Debug, Clone, Copy)]
pub struct FrameClock {
    interval: Duration,
    next: Instant,
}

impl FrameClock {
    /// The first frame is due at `start`.
    pub fn new(start: Instant, interval: Duration) -> Self {
        Self {
            interval,
            next: start,
        }
    }

    /// When the next frame is due.
    pub fn next(&self) -> Instant {
        self.next
    }

    /// True when a frame is due at `now`, and then moves on to the next one.
    /// After a delay longer than one interval, the next frame is one
    /// interval from `now`: frames that were missed are not made up.
    pub fn tick(&mut self, now: Instant) -> bool {
        if now < self.next {
            return false;
        }
        self.next += self.interval;
        if self.next <= now {
            self.next = now + self.interval;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const INTERVAL: Duration = Duration::from_millis(16);

    #[test]
    fn a_frame_is_due_at_the_start_and_then_one_interval_later() {
        let start = Instant::now();
        let mut clock = FrameClock::new(start, INTERVAL);

        assert!(clock.tick(start));
        assert_eq!(clock.next(), start + INTERVAL);
        assert!(!clock.tick(start + INTERVAL / 2));
        assert!(clock.tick(start + INTERVAL));
        assert_eq!(clock.next(), start + INTERVAL * 2);
    }

    #[test]
    fn a_small_delay_keeps_the_rate() {
        let start = Instant::now();
        let mut clock = FrameClock::new(start, INTERVAL);

        assert!(clock.tick(start + Duration::from_millis(3)));

        assert_eq!(clock.next(), start + INTERVAL);
    }

    #[test]
    fn missed_frames_are_not_made_up() {
        let start = Instant::now();
        let mut clock = FrameClock::new(start, INTERVAL);
        let late = start + INTERVAL * 5;

        assert!(clock.tick(late));
        assert_eq!(clock.next(), late + INTERVAL);
        assert!(!clock.tick(late + INTERVAL / 2));
    }
}
