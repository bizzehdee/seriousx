use std::sync::Arc;
use std::time::Instant;

/// One Opus packet, as it left the network.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncodedAudioPacket {
    pub data: Arc<[u8]>,
    /// The RTP time of the packet, in units of 1/48000 second.
    pub timestamp: u64,
    /// When the packet arrived.
    pub received_at: Instant,
    /// False when packets were lost between the previous packet and this
    /// one. A decoder can then conceal the loss.
    pub contiguous: bool,
}
