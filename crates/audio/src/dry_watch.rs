//! Why the sound ran dry (#276): what the system asked for before it, and
//! when the next packet came. It allocates nothing in the output's callback.

use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

use crate::SAMPLE_RATE;

/// The time before the sound ran dry in which the asked sound is counted.
const LOOK_BACK: Duration = Duration::from_millis(100);
/// The most calls that are kept. More come in the time above only where
/// each asks for less than 1.6 ms.
const MOST_CALLS: usize = 64;

/// One time that the sound ran dry, once the packet after it came.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Dry {
    /// From the packet before it to the one after it, as they arrived.
    pub(crate) packet_gap: Duration,
    /// From the arrival of the packet after it to its being handed over.
    pub(crate) handover: Duration,
    /// The sound that the call asked for in which it ran dry.
    pub(crate) block: Duration,
    /// The sound asked for in the 100 ms before, with that call.
    pub(crate) asked: Duration,
}

#[derive(Debug)]
pub(crate) struct DryWatch {
    /// The latest calls: when each came, and the frames it asked for.
    calls: VecDeque<(Instant, usize)>,
    last_packet: Option<Instant>,
    /// The block and the asked frames of the call that ran dry, until the
    /// next packet.
    dry: Option<(usize, usize)>,
}

impl DryWatch {
    pub(crate) fn new() -> Self {
        Self {
            calls: VecDeque::with_capacity(MOST_CALLS),
            last_packet: None,
            dry: None,
        }
    }

    /// Notes a call of the output at `now` for `frames`, in which the sound
    /// ran dry or not.
    pub(crate) fn called(&mut self, now: Instant, frames: usize, ran_dry: bool) {
        if self.calls.len() == MOST_CALLS {
            self.calls.pop_front();
        }
        self.calls.push_back((now, frames));
        if ran_dry {
            let asked = self
                .calls
                .iter()
                .filter(|(at, _)| now.saturating_duration_since(*at) < LOOK_BACK)
                .map(|(_, frames)| frames)
                .sum();
            self.dry = Some((frames, asked));
        }
    }

    /// Notes a packet that arrived at `received_at` and is handed over at
    /// `now`. Gives the time that the sound ran dry before it, if it did.
    pub(crate) fn packet(&mut self, received_at: Instant, now: Instant) -> Option<Dry> {
        let before = self.last_packet.replace(received_at);
        let (block, asked) = self.dry.take()?;
        Some(Dry {
            packet_gap: received_at.saturating_duration_since(before?),
            handover: now.saturating_duration_since(received_at),
            block: time_of(block),
            asked: time_of(asked),
        })
    }
}

/// The time that `frames` samples for each channel take to play.
fn time_of(frames: usize) -> Duration {
    Duration::from_secs_f64(frames as f64 / f64::from(SAMPLE_RATE))
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: Duration = Duration::from_millis(1);

    #[test]
    fn a_late_packet_shows_as_a_long_gap_between_packets() {
        let start = Instant::now();
        let mut watch = DryWatch::new();
        assert_eq!(watch.packet(start, start), None);
        for step in 0..7 {
            watch.called(start + 10 * step * MS, 480, step == 6);
        }

        let dry = watch.packet(start + 65 * MS, start + 67 * MS).unwrap();

        assert_eq!(dry.packet_gap, 65 * MS);
        assert_eq!(dry.handover, 2 * MS);
        assert_eq!(dry.block, 10 * MS);
        assert_eq!(dry.asked, 70 * MS);
        assert_eq!(watch.packet(start + 85 * MS, start + 85 * MS), None);
    }

    #[test]
    fn a_large_block_shows_beside_packets_in_time() {
        let start = Instant::now();
        let mut watch = DryWatch::new();
        watch.packet(start, start);
        watch.called(start, 1920, false);
        watch.called(start + 10 * MS, 1920, true);

        let dry = watch.packet(start + 20 * MS, start + 20 * MS).unwrap();

        assert_eq!(dry.packet_gap, 20 * MS);
        assert_eq!(dry.block, 40 * MS);
        assert_eq!(dry.asked, 80 * MS);
    }

    #[test]
    fn calls_long_before_do_not_count() {
        let start = Instant::now();
        let mut watch = DryWatch::new();
        watch.packet(start, start);
        watch.called(start, 1920, false);
        watch.called(start + 150 * MS, 480, true);

        let dry = watch.packet(start + 160 * MS, start + 160 * MS).unwrap();

        assert_eq!(dry.asked, 10 * MS);
    }
}
