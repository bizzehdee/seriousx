use gpu_video::VideoDeviceExt;
use seriousx_core::{DecoderBackend, GraphicsContext, Unsupported, VideoDecoder};

use crate::GpuVideoDecoder;

/// The backend of the Vulkan Video decoder.
#[derive(Debug, Clone, Copy, Default)]
pub struct GpuVideoBackend;

impl GpuVideoBackend {
    pub const NAME: &'static str = "gpu-video";
}

impl DecoderBackend for GpuVideoBackend {
    fn name(&self) -> &'static str {
        Self::NAME
    }

    fn probe(&self, gfx: &GraphicsContext) -> Result<Box<dyn VideoDecoder>, Unsupported> {
        let video_device = gfx
            .device
            .video()
            .map_err(|_| Unsupported::new("the GPU device was not created for video decode"))?;
        let decoder = GpuVideoDecoder::new(&video_device, &gfx.device, &gfx.queue)
            .map_err(|error| Unsupported::new(format!("the decoder could not start: {error}")))?;
        Ok(Box::new(decoder))
    }
}

#[cfg(test)]
mod tests {
    use seriousx_core::graphics_without_gpu;

    use super::*;

    #[test]
    fn the_backend_is_named_gpu_video() {
        assert_eq!(GpuVideoBackend.name(), "gpu-video");
    }

    #[tokio::test]
    async fn a_device_not_made_for_video_is_refused_with_the_reason() {
        let gfx = graphics_without_gpu().await;

        let refused = GpuVideoBackend.probe(&gfx).err();

        assert_eq!(
            refused.map(|unsupported| unsupported.reason),
            Some("the GPU device was not created for video decode".to_owned())
        );
    }
}
