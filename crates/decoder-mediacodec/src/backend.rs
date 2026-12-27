use seriousx_core::{DecoderBackend, GraphicsContext, Unsupported, VideoDecoder};

use crate::MediaCodecDecoder;

/// The backend of the phone's own H.264 decoder.
#[derive(Debug, Clone, Copy, Default)]
pub struct MediaCodecBackend;

impl MediaCodecBackend {
    pub const NAME: &'static str = "mediacodec";
}

impl DecoderBackend for MediaCodecBackend {
    fn name(&self) -> &'static str {
        Self::NAME
    }

    fn probe(&self, _gfx: &GraphicsContext) -> Result<Box<dyn VideoDecoder>, Unsupported> {
        let decoder = MediaCodecDecoder::open().map_err(Unsupported::new)?;
        Ok(Box::new(decoder))
    }
}
