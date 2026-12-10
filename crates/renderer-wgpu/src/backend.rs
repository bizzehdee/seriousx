use seriousx_core::{GraphicsContext, PresentMode, Renderer, RendererBackend, Unsupported};

use crate::WgpuRenderer;

/// The backend of the `wgpu` renderer.
#[derive(Debug, Clone, Copy, Default)]
pub struct WgpuRendererBackend {
    pub present_mode: PresentMode,
}

impl WgpuRendererBackend {
    pub const NAME: &'static str = "wgpu";
}

impl RendererBackend for WgpuRendererBackend {
    fn name(&self) -> &'static str {
        Self::NAME
    }

    fn probe(&self, gfx: &GraphicsContext) -> Result<Box<dyn Renderer>, Unsupported> {
        Ok(Box::new(WgpuRenderer::new(gfx, self.present_mode)?))
    }
}

#[cfg(test)]
mod tests {
    use seriousx_core::graphics_without_gpu;

    use super::*;

    #[test]
    fn the_backend_is_named_wgpu() {
        assert_eq!(WgpuRendererBackend::default().name(), "wgpu");
    }

    #[tokio::test]
    async fn a_context_without_a_window_is_refused_with_the_reason() {
        let gfx = graphics_without_gpu().await;

        let refused = WgpuRendererBackend::default().probe(&gfx).err();

        assert_eq!(
            refused.map(|unsupported| unsupported.reason),
            Some("the graphics context has no window surface".to_owned())
        );
    }
}
