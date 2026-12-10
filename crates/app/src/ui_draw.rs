//! The UI on the draw thread: the `egui` context, the input that the window
//! thread sends, and the painter for the renderer's paint hook.

use std::time::Instant;

use crate::{system_font, ui_painter::UiPainter};

/// How the system's font is named to `egui`.
const FONT_NAME: &str = "system-monospace";

/// A context with the system's monospace font for all text. Without one,
/// `egui` draws a box for each character, with a warning.
pub(crate) fn new_context() -> egui::Context {
    let context = egui::Context::default();
    let mut fonts = egui::FontDefinitions::empty();
    match system_font::load_monospace_font() {
        Some((path, font)) => {
            tracing::debug!(font = %path.display(), "UI font found");
            fonts.font_data.insert(
                FONT_NAME.to_owned(),
                std::sync::Arc::new(egui::FontData::from_owned(font)),
            );
            for family in [egui::FontFamily::Monospace, egui::FontFamily::Proportional] {
                fonts.families.insert(family, vec![FONT_NAME.to_owned()]);
            }
        }
        None => tracing::warn!(
            "the system has no monospace font that the UI knows; its text cannot be read"
        ),
    }
    context.set_fonts(fonts);
    context
}

/// The UI's state on the draw thread.
pub(crate) struct UiDraw {
    context: egui::Context,
    painter: UiPainter,
    /// The newest input from the window thread, without its events.
    base: egui::RawInput,
    /// The events not yet given to `egui`.
    events: Vec<egui::Event>,
    started: Instant,
}

impl UiDraw {
    pub(crate) fn new(
        context: egui::Context,
        device: &wgpu::Device,
        target_format: wgpu::TextureFormat,
    ) -> Self {
        Self {
            context,
            painter: UiPainter::new(device, target_format),
            base: egui::RawInput::default(),
            events: Vec::new(),
            started: Instant::now(),
        }
    }

    /// Keeps the input that the window thread sent, for the next run.
    pub(crate) fn add_input(&mut self, mut input: egui::RawInput) {
        self.events.append(&mut input.events);
        self.base = input;
    }

    /// Runs `draw` for a target of `size` pixels at `scale` pixels for each
    /// point, with the input kept since the last run, and readies the
    /// painter. Gives what the UI asks of the window.
    pub(crate) fn run(
        &mut self,
        (width, height): (u32, u32),
        scale: f32,
        draw: impl FnMut(&mut egui::Ui),
    ) -> egui::PlatformOutput {
        let scale = if scale > 0.0 { scale } else { 1.0 };
        let mut input = self.base.clone();
        input.events = std::mem::take(&mut self.events);
        input.time = Some(self.started.elapsed().as_secs_f64());
        // The size and scale come from the window as the draw thread last
        // saw it, so that a frame and its UI agree.
        input.screen_rect = Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(width as f32 / scale, height as f32 / scale),
        ));
        input
            .viewports
            .entry(egui::ViewportId::ROOT)
            .or_default()
            .native_pixels_per_point = Some(scale);
        let mut output = self.context.run_ui(input, draw);
        let platform = std::mem::take(&mut output.platform_output);
        self.painter.set(&self.context, output);
        platform
    }

    pub(crate) fn painter(&mut self) -> &mut UiPainter {
        &mut self.painter
    }
}
