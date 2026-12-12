use crate::{DecodeError, EncodedVideoFrame, VideoFrame};

/// Turns encoded frames into pictures.
///
/// `Send`, so that a decoder can run on a thread of its own (T155).
pub trait VideoDecoder: Send {
    /// Takes one complete frame. A decoder never reads network packets.
    fn submit(&mut self, frame: &EncodedVideoFrame) -> Result<(), DecodeError>;

    /// The next decoded picture, when one is ready.
    fn next_frame(&mut self) -> Option<VideoFrame>;
}
