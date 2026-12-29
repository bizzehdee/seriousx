//! Paints `egui`'s output over what the renderer drew, through the
//! renderer's paint hook.

use seriousx_core::{OverPainter, PaintTarget};

/// The last output of the UI, ready to paint.
pub(crate) struct UiPainter {
    renderer: egui_wgpu::Renderer,
    jobs: Vec<egui::ClippedPrimitive>,
    pixels_per_point: f32,
    /// The texture updates not yet applied: `egui` sends each once.
    textures: egui::TexturesDelta,
    /// The textures that no output draws any more, to free. `egui` frees one
    /// in the same output that draws it for the last time.
    unused: Vec<egui::TextureId>,
}

impl UiPainter {
    pub(crate) fn new(device: &wgpu::Device, target_format: wgpu::TextureFormat) -> Self {
        Self {
            renderer: egui_wgpu::Renderer::new(
                device,
                target_format,
                egui_wgpu::RendererOptions::default(),
            ),
            jobs: Vec::new(),
            pixels_per_point: 1.0,
            textures: egui::TexturesDelta::default(),
            unused: Vec::new(),
        }
    }

    /// Takes the output of one run of `context`, to paint from the next
    /// frame on.
    pub(crate) fn set(&mut self, context: &egui::Context, output: egui::FullOutput) {
        self.jobs = context.tessellate(output.shapes, output.pixels_per_point);
        self.pixels_per_point = output.pixels_per_point;
        self.unused.extend(self.textures.free.drain());
        self.textures.append(output.textures_delta);
    }
}

impl OverPainter for UiPainter {
    fn paint(&mut self, target: PaintTarget<'_>) -> Vec<wgpu::CommandBuffer> {
        let PaintTarget {
            device,
            queue,
            encoder,
            view,
            size: (width, height),
        } = target;
        if width == 0 || height == 0 {
            return Vec::new();
        }
        for (id, deltas) in self.textures.set.drain() {
            for delta in &deltas {
                self.renderer.update_texture(device, queue, id, delta);
            }
        }
        // Freeing destroys a texture, and the renderer submits what this
        // paints only after it returns. So what the output being painted
        // frees waits for the next output (#288).
        for id in self.unused.drain(..) {
            self.renderer.free_texture(&id);
        }
        let mut before = Vec::new();
        if !self.jobs.is_empty() {
            let screen = egui_wgpu::ScreenDescriptor {
                size_in_pixels: [width, height],
                pixels_per_point: self.pixels_per_point,
            };
            before = self
                .renderer
                .update_buffers(device, queue, encoder, &self.jobs, &screen);
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("ui"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            self.renderer
                .render(&mut pass.forget_lifetime(), &self.jobs, &screen);
        }
        before
    }
}

impl Drop for UiPainter {
    fn drop(&mut self) {
        // Updates never painted are dropped on purpose: `egui` asserts
        // that none is dropped by mistake.
        self.textures.clear();
    }
}

#[cfg(test)]
mod tests {
    use seriousx_core::{GraphicsContext, graphics_without_gpu};

    use super::*;
    use crate::{delay_overlay, ui_draw::UiDraw};

    const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

    /// Paints what `ui` has ready and submits it, as the renderer does.
    fn paint(gfx: &GraphicsContext, ui: &mut UiDraw, size: (u32, u32)) {
        let target = gfx.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = gfx
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let before = ui.painter().paint(PaintTarget {
            device: &gfx.device,
            queue: &gfx.queue,
            encoder: &mut encoder,
            view: &view,
            size,
        });
        gfx.queue
            .submit(before.into_iter().chain([encoder.finish()]));
    }

    #[tokio::test]
    async fn the_overlay_passes_validation_twice_and_at_another_size() {
        let gfx = graphics_without_gpu().await;
        let mut ui = UiDraw::new(crate::theme::new_context(), &gfx.device, FORMAT);
        let lines = vec![
            "decode 1.4 ms".to_owned(),
            "60 frames per second".to_owned(),
        ];
        let scope = gfx.device.push_error_scope(wgpu::ErrorFilter::Validation);

        for size in [(320, 180), (320, 180), (640, 360)] {
            ui.run(size, 1.5, |root| delay_overlay::show(root, &lines));
            paint(&gfx, &mut ui, size);
        }

        let error = scope.pop().await;
        assert!(error.is_none(), "{error:?}");
    }

    /// The library over the video is closed in the run that still draws its
    /// covers (#288).
    #[tokio::test]
    async fn a_picture_dropped_in_the_run_that_draws_it_is_painted_and_then_freed() {
        const SIZE: (u32, u32) = (320, 180);
        let gfx = graphics_without_gpu().await;
        let mut ui = UiDraw::new(crate::theme::new_context(), &gfx.device, FORMAT);
        let image = egui::ColorImage::filled([4, 4], egui::Color32::WHITE);
        let mut picture = Some(ui.context().load_texture(
            "cover",
            image,
            egui::TextureOptions::LINEAR,
        ));
        let id = picture.as_ref().expect("just loaded").id();
        let scope = gfx.device.push_error_scope(wgpu::ErrorFilter::Validation);

        ui.run(SIZE, 1.0, |root| {
            if let Some(picture) = &picture {
                root.image((picture.id(), egui::vec2(64.0, 64.0)));
            }
        });
        paint(&gfx, &mut ui, SIZE);
        ui.run(SIZE, 1.0, |root| {
            if let Some(picture) = picture.take() {
                root.image((picture.id(), egui::vec2(64.0, 64.0)));
            }
        });
        // The video goes on over the same output of the UI.
        paint(&gfx, &mut ui, SIZE);
        paint(&gfx, &mut ui, SIZE);
        assert!(ui.painter().renderer.texture(&id).is_some());

        ui.run(SIZE, 1.0, |_| {});
        paint(&gfx, &mut ui, SIZE);
        assert!(ui.painter().renderer.texture(&id).is_none());

        let error = scope.pop().await;
        assert!(error.is_none(), "{error:?}");
    }
}
