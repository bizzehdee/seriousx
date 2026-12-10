use std::sync::Arc;
use std::time::Instant;

/// One complete H.264 video frame, as it left the network.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncodedVideoFrame {
    /// The frame in Annex B form.
    pub data: Arc<[u8]>,
    /// The RTP time of the frame, in units of 1/90000 second.
    pub timestamp: u64,
    /// When the last packet of the frame arrived.
    pub received_at: Instant,
    /// False when packets were lost between the previous frame and this one.
    /// A decoder may then need a new keyframe.
    pub contiguous: bool,
}
