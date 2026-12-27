use std::time::Duration;

use crate::{DecodeError, EncodedVideoFrame, VideoFrame};

/// Turns encoded frames into pictures.
///
/// `Send`, so that a decoder can run on a thread of its own (T155).
pub trait VideoDecoder: Send {
    /// Takes one complete frame. A decoder never reads network packets.
    fn submit(&mut self, frame: &EncodedVideoFrame) -> Result<(), DecodeError>;

    /// The next decoded picture, when one is ready.
    fn next_frame(&mut self) -> Option<VideoFrame>;

    /// Whether pictures of frames taken earlier are still to come. Only a
    /// decoder that returns from `submit` before its picture is ready says
    /// so, and its caller then calls `wait` between the frames.
    fn is_working(&self) -> bool {
        false
    }

    /// Waits for a picture that is still to come, for `most` at the longest.
    fn wait(&mut self, most: Duration) -> Result<(), DecodeError> {
        let _ = most;
        Ok(())
    }
}
