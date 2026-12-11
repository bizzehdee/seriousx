use seriousx_core::{DecoderBackend, GraphicsContext, Unsupported, VideoDecoder};

use crate::{FfmpegDecoder, library};

/// The backend of FFmpeg's H.264 decoder, which works where the user has
/// installed FFmpeg 4.4 to 9.1.
#[derive(Debug, Clone, Copy, Default)]
pub struct FfmpegBackend;

impl FfmpegBackend {
    pub const NAME: &'static str = "ffmpeg";
}

impl DecoderBackend for FfmpegBackend {
    fn name(&self) -> &'static str {
        Self::NAME
    }

    fn probe(&self, _gfx: &GraphicsContext) -> Result<Box<dyn VideoDecoder>, Unsupported> {
        let ffmpeg = library::shared().map_err(Unsupported::new)?;
        let decoder = FfmpegDecoder::open(ffmpeg).map_err(Unsupported::new)?;
        Ok(Box::new(decoder))
    }
}

/// Whether an FFmpeg that this backend can use is installed. The first call
/// loads it.
pub fn installed() -> bool {
    library::shared().is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_backend_is_named_ffmpeg() {
        assert_eq!(FfmpegBackend.name(), "ffmpeg");
    }
}
