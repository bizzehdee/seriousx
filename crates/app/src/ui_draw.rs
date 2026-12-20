//! The UI on the draw thread: the `egui` context, the input that the window
//! thread sends, and the painter for the renderer's paint hook.

use std::time::{Duration, Instant};

use crate::{system_font, ui_painter::UiPainter};

/// How the system's font is named to `egui`.
const FONT_NAME: &str = "system-monospace";

/// The shortest wait before a frame that egui asks for: one frame at 60 frames
/// per second, so that a widget that asks for every frame, such as a
/// spinner, does not keep a CPU core busy.
pub(crate) const UI_FRAME: Duration = Duration::from_millis(16);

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
    /// When egui asked to be run again, after the last run.
    repaint_at: Option<Instant>,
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
            repaint_at: None,
        }
    }

    /// Keeps the input that the window thread sent, for the next run.
    pub(crate) fn add_input(&mut self, mut input: egui::RawInput) {
        self.events.append(&mut input.events);
        self.base = input;
    }

    /// Keeps `events` that did not come from the window, such as a
    /// controller's steps (#209), for the next run.
    pub(crate) fn add_events(&mut self, events: Vec<egui::Event>) {
        self.events.extend(events);
    }

    /// Whether a control has the keyboard focus.
    pub(crate) fn focused(&self) -> bool {
        self.context.memory(|memory| memory.focused().is_some())
    }

    /// Runs `draw` for a target of `size` pixels at `scale` pixels for each
    /// point, with the input kept since the last run, and readies the
    /// painter. Gives what the UI asks of the window. Keeps when egui asks to be
    /// run again, for [`Self::repaint_at`].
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
        self.repaint_at = output
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .and_then(|viewport| Instant::now().checked_add(viewport.repaint_delay.max(UI_FRAME)));
        let platform = std::mem::take(&mut output.platform_output);
        self.painter.set(&self.context, output);
        platform
    }

    /// When egui asked, in the last run, to be run again, if it asked: a
    /// popup or a change it shows a frame after an input needs that run.
    pub(crate) fn repaint_at(&self) -> Option<Instant> {
        self.repaint_at
    }

    pub(crate) fn painter(&mut self) -> &mut UiPainter {
        &mut self.painter
    }
}

#[cfg(test)]
mod tests {
    use seriousx_core::graphics_without_gpu;

    use super::*;

    const SIZE: (u32, u32) = (320, 180);

    async fn ui() -> UiDraw {
        let gfx = graphics_without_gpu().await;
        UiDraw::new(
            egui::Context::default(),
            &gfx.device,
            wgpu::TextureFormat::Rgba8Unorm,
        )
    }

    /// Runs frames until egui stops asking for one by itself, as it does
    /// while it lays out its first frames. False if it never stops.
    fn settle(ui: &mut UiDraw) -> bool {
        (0..10).any(|_| {
            ui.run(SIZE, 1.0, |root| {
                root.label("settled");
            });
            ui.repaint_at().is_none()
        })
    }

    #[tokio::test]
    async fn a_frame_that_asks_nothing_gives_no_time() {
        let mut ui = ui().await;
        assert!(settle(&mut ui));
    }

    #[tokio::test]
    async fn a_repaint_at_once_comes_after_one_frame() {
        let mut ui = ui().await;
        assert!(settle(&mut ui));
        let before = Instant::now();

        ui.run(SIZE, 1.0, |root| root.ctx().request_repaint());

        let at = ui.repaint_at().expect("a repaint was asked for");
        assert!(at >= before + UI_FRAME, "{:?}", at - before);
        assert!(at <= Instant::now() + UI_FRAME);
    }

    #[tokio::test]
    async fn a_later_repaint_comes_after_its_delay() {
        let mut ui = ui().await;
        assert!(settle(&mut ui));
        let delay = Duration::from_secs(1);
        let before = Instant::now();

        ui.run(SIZE, 1.0, |root| root.ctx().request_repaint_after(delay));

        let at = ui.repaint_at().expect("a repaint was asked for");
        assert!(at >= before + delay);
        assert!(at <= Instant::now() + delay);
    }
}
