use seriousx_core::{
    GraphicsContext, PresentMode, Renderer, RendererBackend, ScalingFilter, Unsupported,
};

use crate::WgpuRenderer;

/// The backend of the `wgpu` renderer.
#[derive(Debug, Clone, Copy, Default)]
pub struct WgpuRendererBackend {
    pub present_mode: PresentMode,
    pub scaling: ScalingFilter,
}

impl WgpuRendererBackend {
    pub const NAME: &'static str = "wgpu";
}

impl RendererBackend for WgpuRendererBackend {
    fn name(&self) -> &'static str {
        Self::NAME
    }

    fn probe(&self, gfx: &GraphicsContext) -> Result<Box<dyn Renderer>, Unsupported> {
        Ok(Box::new(WgpuRenderer::new(
            gfx,
            self.present_mode,
            self.scaling,
        )?))
    }
}

/// The `wgpu` renderer on `wgpu`'s software adapter (T131): WARP on Windows,
/// llvmpipe on Linux. The GPU context must have been made on that adapter.
#[derive(Debug, Clone, Copy, Default)]
pub struct SoftwareRendererBackend {
    pub present_mode: PresentMode,
    pub scaling: ScalingFilter,
}

impl SoftwareRendererBackend {
    pub const NAME: &'static str = "software";
}

/// Whether an adapter of `device_type` is a software one.
fn is_software(device_type: wgpu::DeviceType) -> bool {
    device_type == wgpu::DeviceType::Cpu
}

impl RendererBackend for SoftwareRendererBackend {
    fn name(&self) -> &'static str {
        Self::NAME
    }

    fn probe(&self, gfx: &GraphicsContext) -> Result<Box<dyn Renderer>, Unsupported> {
        if !is_software(gfx.adapter.get_info().device_type) {
            return Err(Unsupported::new(
                "the graphics context is not on a software adapter",
            ));
        }
        Ok(Box::new(WgpuRenderer::new(
            gfx,
            self.present_mode,
            self.scaling,
        )?))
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

    #[test]
    fn only_a_cpu_adapter_is_a_software_one() {
        assert_eq!(SoftwareRendererBackend::default().name(), "software");
        assert!(is_software(wgpu::DeviceType::Cpu));
        for device_type in [
            wgpu::DeviceType::DiscreteGpu,
            wgpu::DeviceType::IntegratedGpu,
            wgpu::DeviceType::VirtualGpu,
            wgpu::DeviceType::Other,
        ] {
            assert!(!is_software(device_type), "{device_type:?}");
        }
    }

    #[tokio::test]
    async fn on_the_cpu_test_device_only_the_missing_window_is_refused() {
        let gfx = graphics_without_gpu().await;
        assert_eq!(gfx.adapter.get_info().device_type, wgpu::DeviceType::Cpu);

        let refused = SoftwareRendererBackend::default().probe(&gfx).err();

        assert_eq!(
            refused.map(|unsupported| unsupported.reason),
            Some("the graphics context has no window surface".to_owned())
        );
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
