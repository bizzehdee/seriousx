//! An MPEG transport stream of the console's video and sound, shared by
//! the relay to OBS (#206) and the instant replay (#207): the muxer, the
//! clock that times both streams, and the gate that holds the video back
//! until a keyframe.

mod muxer;

use std::time::Instant;

pub(crate) use muxer::{PACKET_SIZE, TsMuxer};

/// The clock of the stream's timestamps, and of the sound's RTP time.
pub(crate) const TS_CLOCK: u64 = 90_000;
const AUDIO_CLOCK: u64 = 48_000;

/// Puts the video's and the sound's RTP times on one 90 kHz clock: each
/// stream's first RTP time is tied to its arrival, measured from the first
/// arrival of either, and later times follow by their RTP difference.
#[derive(Debug, Default)]
pub(crate) struct Clock {
    epoch: Option<Instant>,
    video: Option<Anchor>,
    audio: Option<Anchor>,
}

#[derive(Debug, Clone, Copy)]
struct Anchor {
    rtp: u64,
    /// The PTS of the first item.
    pts: u64,
}

impl Clock {
    /// The PTS of a frame with RTP time `rtp` (90 kHz) received `at`.
    pub(crate) fn video(&mut self, rtp: u64, at: Instant) -> u64 {
        let epoch = *self.epoch.get_or_insert(at);
        let anchor = *self.video.get_or_insert(Anchor {
            rtp,
            pts: ticks_since(epoch, at),
        });
        anchor.pts + rtp.saturating_sub(anchor.rtp)
    }

    /// The PTS of a sound packet with RTP time `rtp` (48 kHz) received
    /// `at`.
    pub(crate) fn audio(&mut self, rtp: u64, at: Instant) -> u64 {
        let epoch = *self.epoch.get_or_insert(at);
        let anchor = *self.audio.get_or_insert(Anchor {
            rtp,
            pts: ticks_since(epoch, at),
        });
        anchor.pts + rtp.saturating_sub(anchor.rtp) * TS_CLOCK / AUDIO_CLOCK
    }
}

/// The time from `epoch` to `at` in 90 kHz ticks.
fn ticks_since(epoch: Instant, at: Instant) -> u64 {
    let elapsed = at.saturating_duration_since(epoch);
    (elapsed.as_micros() * u128::from(TS_CLOCK) / 1_000_000) as u64
}

/// Holds the video back from the start, and after a lost frame, until a
/// keyframe, so that a reader never gets a picture it cannot decode.
#[derive(Debug)]
pub(crate) struct Gate {
    expected: u64,
    waiting: bool,
}

impl Default for Gate {
    fn default() -> Self {
        Self {
            expected: 0,
            waiting: true,
        }
    }
}

impl Gate {
    /// Whether frame `number` goes out. `contiguous` is false when packets
    /// were lost before it.
    pub(crate) fn pass(&mut self, number: u64, contiguous: bool, keyframe: bool) -> bool {
        if number != self.expected || !contiguous {
            self.waiting = true;
        }
        self.expected = number + 1;
        if keyframe {
            self.waiting = false;
        }
        !self.waiting
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn both_streams_go_on_one_clock_from_their_arrival() {
        let start = Instant::now();
        let mut clock = Clock::default();

        // RTP clocks start at unrelated values.
        assert_eq!(clock.video(1_000_000, start), 0);
        assert_eq!(clock.audio(7, start + Duration::from_millis(10)), 900);
        // Then each follows its own RTP time, whatever the arrival.
        assert_eq!(
            clock.video(1_001_500, start + Duration::from_secs(9)),
            1_500
        );
        assert_eq!(clock.audio(7 + 960, start), 900 + 1_800);
    }

    #[test]
    fn the_video_waits_for_a_keyframe_at_the_start_and_after_a_gap() {
        let mut gate = Gate::default();

        assert!(!gate.pass(0, true, false), "before the first keyframe");
        assert!(gate.pass(1, true, true));
        assert!(gate.pass(2, true, false));
        assert!(!gate.pass(4, true, false), "frame 3 was dropped");
        assert!(!gate.pass(5, true, false));
        assert!(gate.pass(6, true, true));
        assert!(!gate.pass(7, false, false), "packets were lost");
        assert!(gate.pass(8, true, true));
    }
}

/// The test fixture of the relay and the replay.
#[cfg(test)]
pub(crate) mod fixture {
    /// The frames of `tests/fixtures/relay/testsrc-64x64.h264`: each starts
    /// at an access unit delimiter.
    pub(crate) fn frames() -> Vec<Vec<u8>> {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/relay/testsrc-64x64.h264"
        );
        let data = std::fs::read(path).unwrap();
        let starts: Vec<usize> = (0..data.len() - 4)
            .filter(|&i| data[i..i + 5] == [0, 0, 0, 1, 0x09])
            .chain(std::iter::once(data.len()))
            .collect();
        starts
            .windows(2)
            .map(|pair| data[pair[0]..pair[1]].to_vec())
            .collect()
    }
}
