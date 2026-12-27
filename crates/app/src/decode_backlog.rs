//! The frames that wait for the decode thread, and when they are given up
//! (#284).

use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

use seriousx_core::EncodedVideoFrame;

use crate::h264_units;

/// How long a frame may wait for the decoder. A decoder that is only held up
/// for a moment catches up within it; one that is too slow for the stream
/// would fall behind without end.
pub(crate) const MOST_BEHIND: Duration = Duration::from_millis(250);

/// What the decoder does next.
#[derive(Debug, PartialEq)]
pub(crate) enum Next {
    Decode(EncodedVideoFrame),
    /// Frames were given up, and the stream goes on from a keyframe that has
    /// yet to come.
    AskForKeyframe,
    /// No frame waits.
    Nothing,
}

#[derive(Default)]
pub(crate) struct DecodeBacklog {
    waiting: VecDeque<EncodedVideoFrame>,
    /// Whether frames are given up until a keyframe comes, as each builds on
    /// those before it.
    skipping: bool,
}

impl DecodeBacklog {
    pub(crate) fn push(&mut self, frame: EncodedVideoFrame) {
        self.waiting.push_back(frame);
    }

    pub(crate) fn next(&mut self, now: Instant) -> Next {
        let Some(oldest) = self.waiting.front() else {
            return Next::Nothing;
        };
        let behind = now.saturating_duration_since(oldest.received_at);
        if !self.skipping && behind > MOST_BEHIND {
            tracing::warn!(
                behind_ms = behind.as_millis(),
                frames = self.waiting.len(),
                "the decoder is too slow for the stream; the waiting frames are given up"
            );
            self.skipping = true;
        }
        if self.skipping {
            let keyframe = self
                .waiting
                .iter()
                .rposition(|frame| h264_units::contents(&frame.data).idr);
            let Some(keyframe) = keyframe else {
                self.waiting.clear();
                return Next::AskForKeyframe;
            };
            self.waiting.drain(..keyframe);
            self.skipping = false;
        }
        self.waiting.pop_front().map_or(Next::Nothing, Next::Decode)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    const SLICE: [u8; 5] = [0, 0, 1, 0x41, 0x9a];
    const KEYFRAME: [u8; 5] = [0, 0, 1, 0x65, 0x88];

    fn frame(data: [u8; 5], received_at: Instant) -> EncodedVideoFrame {
        EncodedVideoFrame {
            data: Arc::from(&data[..]),
            timestamp: 0,
            received_at,
            contiguous: true,
        }
    }

    #[test]
    fn frames_that_wait_a_moment_are_decoded_in_order() {
        let start = Instant::now();
        let mut backlog = DecodeBacklog::default();
        let later = start + Duration::from_millis(16);
        backlog.push(frame(SLICE, start));
        backlog.push(frame(SLICE, later));

        let now = start + MOST_BEHIND;
        assert_eq!(backlog.next(now), Next::Decode(frame(SLICE, start)));
        assert_eq!(backlog.next(now), Next::Decode(frame(SLICE, later)));
        assert_eq!(backlog.next(now), Next::Nothing);
    }

    #[test]
    fn frames_that_wait_too_long_are_given_up_until_a_keyframe_comes() {
        let start = Instant::now();
        let mut backlog = DecodeBacklog::default();
        for _ in 0..3 {
            backlog.push(frame(SLICE, start));
        }

        let now = start + MOST_BEHIND + Duration::from_millis(1);
        assert_eq!(backlog.next(now), Next::AskForKeyframe);
        assert_eq!(backlog.next(now), Next::Nothing);
        // A frame that builds on those given up; the request can be lost, so
        // it is made again.
        backlog.push(frame(SLICE, now));
        assert_eq!(backlog.next(now), Next::AskForKeyframe);
        backlog.push(frame(KEYFRAME, now));
        backlog.push(frame(SLICE, now));
        assert_eq!(backlog.next(now), Next::Decode(frame(KEYFRAME, now)));
        assert_eq!(backlog.next(now), Next::Decode(frame(SLICE, now)));
    }

    #[test]
    fn a_keyframe_among_the_waiting_frames_is_gone_on_from() {
        let start = Instant::now();
        let mut backlog = DecodeBacklog::default();
        let now = start + MOST_BEHIND + Duration::from_millis(1);
        backlog.push(frame(KEYFRAME, start));
        backlog.push(frame(SLICE, start));
        backlog.push(frame(KEYFRAME, now));

        assert_eq!(backlog.next(now), Next::Decode(frame(KEYFRAME, now)));
        assert_eq!(backlog.next(now), Next::Nothing);
    }
}
