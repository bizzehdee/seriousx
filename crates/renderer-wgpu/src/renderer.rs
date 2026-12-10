use std::sync::Arc;

use seriousx_core::{
    FrameData, GraphicsContext, Overlay, PresentMode, RenderError, Renderer, Unsupported,
    VideoFrame,
};

use crate::{Nv12Painter, overlay_painter::OverlayPainter, present_mode_choice, system_font};

/// Presents frames in system memory on the window's surface.
///
/// The caller reports the window's size with `resize` before the first
/// frame. Until then, and while the window has no area, frames are dropped.
pub struct WgpuRenderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    surface: Arc<wgpu::Surface<'static>>,
    config: wgpu::SurfaceConfiguration,
    configured: bool,
    painter: Nv12Painter,
    /// Absent when the system has no font for it.
    overlay: Option<OverlayPainter>,
}

impl WgpuRenderer {
    pub fn new(gfx: &GraphicsContext, present_mode: PresentMode) -> Result<Self, Unsupported> {
        let surface = gfx
            .surface
            .clone()
            .ok_or_else(|| Unsupported::new("the graphics context has no window surface"))?;
        let capabilities = surface.get_capabilities(&gfx.adapter);
        let format = capabilities
            .formats
            .iter()
            .copied()
            .find(|format| {
                matches!(
                    format.remove_srgb_suffix(),
                    wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Rgba8Unorm
                )
            })
            .ok_or_else(|| {
                Unsupported::new("the GPU cannot present 8-bit colour to this window")
            })?;
        let (mode, fell_back) =
            present_mode_choice::choose(present_mode, &capabilities.present_modes);
        if fell_back {
            tracing::warn!(wanted = ?present_mode, used = ?mode, "the driver lacks the present mode");
        }
        let target_format = format.remove_srgb_suffix();
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            color_space: wgpu::SurfaceColorSpace::Auto,
            width: 0,
            height: 0,
            present_mode: mode,
            desired_maximum_frame_latency: 1,
            alpha_mode: wgpu::CompositeAlphaMode::Auto,
            view_formats: if target_format == format {
                Vec::new()
            } else {
                vec![target_format]
            },
        };
        tracing::debug!(?format, present_mode = ?mode, "renderer ready");
        let overlay = match system_font::load_monospace_font() {
            Some((path, font)) => {
                tracing::debug!(font = %path.display(), "overlay font found");
                Some(OverlayPainter::new(&gfx.device, target_format, Some(font)))
            }
            None => {
                tracing::warn!(
                    "the system has no monospace font that the overlay knows; the overlay is off"
                );
                None
            }
        };
        Ok(Self {
            device: gfx.device.clone(),
            queue: gfx.queue.clone(),
            surface,
            painter: Nv12Painter::new(&gfx.device, target_format),
            overlay,
            config,
            configured: false,
        })
    }

    fn configure(&mut self) {
        self.configured = self.config.width > 0 && self.config.height > 0;
        if self.configured {
            self.surface.configure(&self.device, &self.config);
        }
    }

    fn draw_and_present(&mut self, texture: wgpu::SurfaceTexture, picture: &FrameData) {
        let view = texture.texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(self.config.format.remove_srgb_suffix()),
            ..Default::default()
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let target_size = (self.config.width, self.config.height);
        match picture {
            FrameData::Cpu(_) => self.painter.draw(&mut encoder, &view, target_size),
            FrameData::Gpu(gpu) => {
                self.painter
                    .draw_gpu_picture(&self.device, &mut encoder, &view, target_size, gpu);
            }
        }
        let before = match &mut self.overlay {
            Some(overlay) => {
                overlay.draw(&self.device, &self.queue, &mut encoder, &view, target_size)
            }
            None => Vec::new(),
        };
        self.queue
            .submit(before.into_iter().chain([encoder.finish()]));
        self.queue.present(texture);
    }
}

impl Renderer for WgpuRenderer {
    /// True: the renderer draws on the shared device, which holds every
    /// decoder's pictures.
    fn accepts_gpu_frames(&self) -> bool {
        true
    }

    fn present(&mut self, frame: VideoFrame) -> Result<(), RenderError> {
        check_device(&self.device, &frame.data)?;
        if !self.configured {
            tracing::debug!("frame dropped: the window has no area");
            return Ok(());
        }
        if let FrameData::Cpu(picture) = &frame.data {
            self.painter.upload(&self.device, &self.queue, picture);
        }
        match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(texture) => {
                self.draw_and_present(texture, &frame.data);
            }
            wgpu::CurrentSurfaceTexture::Suboptimal(texture) => {
                self.draw_and_present(texture, &frame.data);
                self.configure();
            }
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                tracing::debug!("frame dropped: the surface changed");
                self.configure();
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                tracing::debug!("frame dropped: the surface is not ready");
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                return Err(RenderError::Failed(
                    "the surface did not give a texture".to_owned(),
                ));
            }
        }
        Ok(())
    }

    fn resize(&mut self, (width, height): (u32, u32)) {
        self.config.width = width;
        self.config.height = height;
        self.configure();
    }

    fn set_overlay(&mut self, overlay: Overlay) {
        if let Some(painter) = &mut self.overlay {
            painter.set(overlay);
        }
    }
}

/// A picture in GPU memory can be drawn only on the device that holds it.
fn check_device(own: &wgpu::Device, picture: &FrameData) -> Result<(), RenderError> {
    match picture {
        FrameData::Gpu(gpu) if gpu.device != *own => Err(RenderError::GpuFrameNotAccepted),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use seriousx_core::{GpuTexture, Nv12Planes, graphics_without_gpu};

    use super::*;

    fn gpu_picture(device: &wgpu::Device) -> FrameData {
        let view = |format| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: None,
                    size: wgpu::Extent3d {
                        width: 2,
                        height: 2,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&wgpu::TextureViewDescriptor::default())
        };
        FrameData::Gpu(GpuTexture {
            size: (2, 2),
            y: view(wgpu::TextureFormat::R8Unorm),
            uv: view(wgpu::TextureFormat::Rg8Unorm),
            device: device.clone(),
        })
    }

    #[tokio::test]
    async fn a_picture_on_the_own_device_is_taken() {
        let gfx = graphics_without_gpu().await;

        assert_eq!(check_device(&gfx.device, &gpu_picture(&gfx.device)), Ok(()));
    }

    #[tokio::test]
    async fn a_picture_on_another_device_is_refused() {
        // From the same instance: `wgpu` tells devices apart by an index that
        // each instance counts on its own.
        let own = graphics_without_gpu().await;
        let (other, _queue) = own
            .adapter
            .request_device(&wgpu::DeviceDescriptor::default())
            .await
            .expect("the noop adapter gives a second device");

        assert_eq!(
            check_device(&own.device, &gpu_picture(&other)),
            Err(RenderError::GpuFrameNotAccepted)
        );
    }

    #[tokio::test]
    async fn a_picture_in_system_memory_is_always_taken() {
        let gfx = graphics_without_gpu().await;
        let planes = Nv12Planes::new((2, 2), vec![16; 4], vec![128; 2]).unwrap();

        assert_eq!(check_device(&gfx.device, &FrameData::Cpu(planes)), Ok(()));
    }
}
