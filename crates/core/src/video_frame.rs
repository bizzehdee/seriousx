use std::time::Instant;

use crate::FrameData;

/// One decoded video frame.
///
/// Both times travel with the frame, so that the delay of each stage can be
/// measured in the same way for every decoder and renderer.
#[derive(Debug, Clone)]
pub struct VideoFrame {
    pub data: FrameData,
    /// When the last packet of the frame arrived.
    pub received_at: Instant,
    /// When the decoder finished the frame.
    pub decoded_at: Instant,
}

impl VideoFrame {
    /// The width and height in pixels.
    pub fn size(&self) -> (u32, u32) {
        self.data.size()
    }
}
