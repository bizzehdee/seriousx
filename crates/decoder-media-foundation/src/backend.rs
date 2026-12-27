use seriousx_core::{DecoderBackend, GraphicsContext, Unsupported, VideoDecoder};

use crate::{MediaFoundationDecoder, platform};

/// The backend of Windows' own H.264 decoder.
#[derive(Debug, Clone, Copy, Default)]
pub struct MediaFoundationBackend;

impl MediaFoundationBackend {
    pub const NAME: &'static str = "media-foundation";
}

impl DecoderBackend for MediaFoundationBackend {
    fn name(&self) -> &'static str {
        Self::NAME
    }

    fn probe(&self, _gfx: &GraphicsContext) -> Result<Box<dyn VideoDecoder>, Unsupported> {
        let decoder = MediaFoundationDecoder::open().map_err(Unsupported::new)?;
        Ok(Box::new(decoder))
    }
}

/// Whether this Windows has Media Foundation. The first call loads it.
pub fn installed() -> bool {
    platform::shared().is_ok()
}
