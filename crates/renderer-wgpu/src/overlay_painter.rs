use std::sync::Arc;

use seriousx_core::Overlay;

/// The overlay's distance from the window's top left corner, in logical
/// pixels.
const MARGIN: f32 = 8.0;
/// The panel behind the text: black, mostly opaque, so that the text can be
/// read over any picture.
const PANEL_ALPHA: u8 = 190;
/// How the overlay's font is named to `egui`.
const FONT_NAME: &str = "system-monospace";

/// Draws the overlay's lines with `egui` over what a target holds.
pub(crate) struct OverlayPainter {
    context: egui::Context,
    renderer: egui_wgpu::Renderer,
    overlay: Overlay,
}

impl OverlayPainter {
    /// `font` is the content of a font file. Without one, `egui` draws a box
    /// for each character, which only tests want.
    pub(crate) fn new(
        device: &wgpu::Device,
        target_format: wgpu::TextureFormat,
        font: Option<Vec<u8>>,
    ) -> Self {
        let context = egui::Context::default();
        let mut fonts = egui::FontDefinitions::empty();
        if let Some(font) = font {
            fonts.font_data.insert(
                FONT_NAME.to_owned(),
                Arc::new(egui::FontData::from_owned(font)),
            );
            for family in [egui::FontFamily::Monospace, egui::FontFamily::Proportional] {
                fonts.families.insert(family, vec![FONT_NAME.to_owned()]);
            }
        }
        context.set_fonts(fonts);
        Self {
            context,
            renderer: egui_wgpu::Renderer::new(
                device,
                target_format,
                egui_wgpu::RendererOptions::default(),
            ),
            overlay: Overlay::default(),
        }
    }

    pub(crate) fn set(&mut self, overlay: Overlay) {
        self.overlay = overlay;
    }

    /// Records the overlay into `encoder`, over what `target` holds. Gives
    /// the command buffers that must be submitted before `encoder`.
    pub(crate) fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        (width, height): (u32, u32),
    ) -> Vec<wgpu::CommandBuffer> {
        if self.overlay.lines.is_empty() || width == 0 || height == 0 {
            return Vec::new();
        }
        let scale = if self.overlay.scale > 0.0 {
            self.overlay.scale
        } else {
            1.0
        };
        self.context.set_pixels_per_point(scale);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(width as f32 / scale, height as f32 / scale),
            )),
            ..egui::RawInput::default()
        };
        let lines = &self.overlay.lines;
        let mut output = self.context.run_ui(input, |ui| {
            egui::Area::new(egui::Id::unique("delay overlay"))
                .fixed_pos(egui::pos2(MARGIN, MARGIN))
                .show(ui.ctx(), |ui| {
                    egui::Frame::new()
                        .fill(egui::Color32::from_black_alpha(PANEL_ALPHA))
                        .inner_margin(6)
                        .corner_radius(4)
                        .show(ui, |ui| {
                            for line in lines {
                                ui.label(
                                    egui::RichText::new(line)
                                        .monospace()
                                        .color(egui::Color32::WHITE),
                                );
                            }
                        });
                });
        });

        let jobs = self
            .context
            .tessellate(std::mem::take(&mut output.shapes), output.pixels_per_point);
        // Each update is taken out: `egui` checks that none is left behind.
        for (id, deltas) in output.textures_delta.set.drain() {
            for delta in &deltas {
                self.renderer.update_texture(device, queue, id, delta);
            }
        }
        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [width, height],
            pixels_per_point: output.pixels_per_point,
        };
        let before = self
            .renderer
            .update_buffers(device, queue, encoder, &jobs, &screen);
        let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("overlay"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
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
            .render(&mut pass.forget_lifetime(), &jobs, &screen);
        for id in output.textures_delta.free.drain() {
            self.renderer.free_texture(&id);
        }
        before
    }
}

#[cfg(test)]
mod tests {
    use seriousx_core::graphics_without_gpu;

    use super::*;

    #[tokio::test]
    async fn the_overlay_passes_validation_twice_and_at_another_size() {
        let gfx = graphics_without_gpu().await;
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let mut painter = OverlayPainter::new(&gfx.device, format, None);
        painter.set(Overlay {
            lines: vec![
                "decode 1.4 ms".to_owned(),
                "60 frames per second".to_owned(),
            ],
            scale: 1.5,
        });
        let scope = gfx.device.push_error_scope(wgpu::ErrorFilter::Validation);

        for size in [(320, 180), (320, 180), (640, 360)] {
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
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            let view = target.create_view(&wgpu::TextureViewDescriptor::default());
            let mut encoder = gfx
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
            let before = painter.draw(&gfx.device, &gfx.queue, &mut encoder, &view, size);
            gfx.queue
                .submit(before.into_iter().chain([encoder.finish()]));
        }

        let error = scope.pop().await;
        assert!(error.is_none(), "{error:?}");
    }
}
