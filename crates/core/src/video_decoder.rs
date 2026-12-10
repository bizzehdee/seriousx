use crate::{DecodeError, EncodedVideoFrame, VideoFrame};

/// Turns encoded frames into pictures.
pub trait VideoDecoder {
    /// Takes one complete frame. A decoder never reads network packets.
    fn submit(&mut self, frame: &EncodedVideoFrame) -> Result<(), DecodeError>;

    /// The next decoded picture, when one is ready.
    fn next_frame(&mut self) -> Option<VideoFrame>;
}
