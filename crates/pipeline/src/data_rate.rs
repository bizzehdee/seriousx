use std::time::Instant;

/// Counts the bytes of encoded video that arrive, and gives their rate over
/// each period, for the latency overlay (T141).
#[derive(Debug, Default)]
pub struct DataRate {
    started: Option<Instant>,
    bytes: u64,
}

impl DataRate {
    pub fn new() -> Self {
        Self::default()
    }

    /// Counts `bytes` that arrived at `at`. The first count of a period
    /// starts it.
    pub fn add(&mut self, bytes: usize, at: Instant) {
        self.started.get_or_insert(at);
        self.bytes += bytes as u64;
    }

    /// The rate in bits per second from the period's start to `now`, and a
    /// new period from `now`. `None` before anything was counted, or when no
    /// time has passed.
    pub fn take(&mut self, now: Instant) -> Option<f64> {
        let started = self.started?;
        let seconds = now.saturating_duration_since(started).as_secs_f64();
        let rate = (seconds > 0.0).then(|| self.bytes as f64 * 8.0 / seconds);
        *self = Self {
            started: Some(now),
            bytes: 0,
        };
        rate
    }
}

/// The overlay's line for a rate in bits per second.
pub fn bitrate_line(bits_per_second: f64) -> String {
    format!(
        "{:<8}{:>6.1} Mbit/s",
        "bitrate",
        bits_per_second / 1_000_000.0
    )
}

/// The overlay's line for a picture of `width` by `height` pixels.
pub fn resolution_line((width, height): (u32, u32)) -> String {
    format!("resolution {width}×{height}")
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn the_rate_is_the_bits_over_the_period() {
        let start = Instant::now();
        let mut rate = DataRate::new();
        for index in 0..60 {
            rate.add(25_000, start + Duration::from_millis(index * 16));
        }

        let bits = rate.take(start + Duration::from_secs(1)).unwrap();

        assert!((bits - 12_000_000.0).abs() < 1.0, "{bits}");
    }

    #[test]
    fn each_take_starts_a_new_period() {
        let start = Instant::now();
        let mut rate = DataRate::new();
        rate.add(1_000_000, start);
        rate.take(start + Duration::from_secs(1)).unwrap();

        rate.add(125_000, start + Duration::from_millis(1500));
        let bits = rate.take(start + Duration::from_secs(2)).unwrap();

        assert!((bits - 1_000_000.0).abs() < 1.0, "{bits}");
    }

    #[test]
    fn nothing_counted_gives_no_rate() {
        let now = Instant::now();
        let mut rate = DataRate::new();

        assert_eq!(rate.take(now), None);
        rate.add(10, now);
        assert_eq!(rate.take(now), None);
    }

    #[test]
    fn the_lines_name_the_rate_and_the_size() {
        assert_eq!(bitrate_line(12_345_678.0), "bitrate   12.3 Mbit/s");
        assert_eq!(resolution_line((1920, 1080)), "resolution 1920×1080");
    }
}
