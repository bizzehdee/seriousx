//! The spread of a set of durations, for measuring (T153, T154).

use std::time::Duration;

/// Durations counted in buckets of a fixed step, and one bucket above a
/// limit, with the largest kept exactly. A percentile is the upper edge of
/// its bucket: no delay of that rank is longer.
pub struct Spread {
    step: Duration,
    counts: Vec<u64>,
    above: u64,
    count: u64,
    max: Duration,
}

impl Spread {
    /// Buckets of `step` up to `limit`.
    pub fn new(step: Duration, limit: Duration) -> Self {
        let buckets = (limit.as_nanos() / step.as_nanos()) as usize;
        Self {
            step,
            counts: vec![0; buckets],
            above: 0,
            count: 0,
            max: Duration::ZERO,
        }
    }

    pub fn add(&mut self, time: Duration) {
        let bucket = (time.as_nanos() / self.step.as_nanos()) as usize;
        match self.counts.get_mut(bucket) {
            Some(count) => *count += 1,
            None => self.above += 1,
        }
        self.count += 1;
        self.max = self.max.max(time);
    }

    /// The delay at or below which `fraction` of all fall, by nearest rank.
    pub fn percentile(&self, fraction: f64) -> Option<Duration> {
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

    /// The median, the 95th and 99th percentiles and the maximum; none
    /// before the first duration.
    pub fn figures(&self) -> Option<SpreadFigures> {
        Some(SpreadFigures {
            median: self.percentile(0.5)?,
            p95: self.percentile(0.95)?,
            p99: self.percentile(0.99)?,
            max: self.max,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpreadFigures {
    pub median: Duration,
    pub p95: Duration,
    pub p99: Duration,
    pub max: Duration,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(milliseconds: u64) -> Duration {
        Duration::from_millis(milliseconds)
    }

    #[test]
    fn the_percentiles_are_the_upper_edges_of_their_buckets() {
        let mut spread = Spread::new(Duration::from_micros(50), Duration::from_millis(250));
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
        let mut spread = Spread::new(Duration::from_micros(50), Duration::from_millis(250));
        spread.add(Duration::from_micros(1_010));

        assert_eq!(spread.percentile(0.5), Some(Duration::from_micros(1_010)));
    }

    #[test]
    fn delays_above_the_limit_give_the_largest() {
        let mut spread = Spread::new(Duration::from_micros(50), Duration::from_millis(250));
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
        assert_eq!(
            Spread::new(Duration::from_micros(10), Duration::from_millis(50)).figures(),
            None
        );
    }
}
