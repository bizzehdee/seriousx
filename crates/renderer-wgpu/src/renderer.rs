use std::sync::Arc;

use seriousx_core::{
    FrameData, GraphicsContext, PresentMode, RenderError, Renderer, Unsupported, VideoFrame,
};

use crate::{Nv12Painter, present_mode_choice};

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
        Ok(Self {
            device: gfx.device.clone(),
            queue: gfx.queue.clone(),
            surface,
            painter: Nv12Painter::new(&gfx.device, target_format),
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

    fn draw_and_present(&mut self, texture: wgpu::SurfaceTexture) {
        let view = texture.texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(self.config.format.remove_srgb_suffix()),
            ..Default::default()
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        self.painter
            .draw(&mut encoder, &view, (self.config.width, self.config.height));
        self.queue.submit([encoder.finish()]);
        self.queue.present(texture);
    }
}

impl Renderer for WgpuRenderer {
    fn accepts_gpu_frames(&self) -> bool {
        false
    }

    fn present(&mut self, frame: VideoFrame) -> Result<(), RenderError> {
        let FrameData::Cpu(picture) = &frame.data else {
            return Err(RenderError::GpuFrameNotAccepted);
        };
        if !self.configured {
            tracing::debug!("frame dropped: the window has no area");
            return Ok(());
        }
        self.painter.upload(&self.device, &self.queue, picture);
        match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(texture) => self.draw_and_present(texture),
            wgpu::CurrentSurfaceTexture::Suboptimal(texture) => {
                self.draw_and_present(texture);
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
}
