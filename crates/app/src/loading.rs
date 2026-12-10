//! The loading screen: the logo, the name, "Loading" and a spinner, shown
//! while the window waits, until the console's first picture.

use std::time::Duration;

use crate::logo;

/// How often the window is redrawn while the loading screen shows, so that
/// the spinner moves: about 30 times a second.
pub(crate) const REDRAW: Duration = Duration::from_millis(33);

/// The logo's width and height, in points.
const LOGO_SIZE: f32 = 128.0;
/// The size of the name, in points.
const NAME_SIZE: f32 = 32.0;
/// The height of everything on the screen, in points, to centre it.
const CONTENT_HEIGHT: f32 = 260.0;

/// Draws the loading screen in `ui`, with `detail` in small type beneath,
/// such as the console that a session starts on, and the lines of the
/// session's `progress` beneath that.
pub(crate) fn show(ui: &mut egui::Ui, detail: Option<&str>, progress: &[String]) {
    ui.vertical_centered(|ui| {
        ui.add_space(((ui.available_height() - CONTENT_HEIGHT) / 2.0).max(0.0));
        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(LOGO_SIZE, LOGO_SIZE), egui::Sense::hover());
        logo::paint(ui.painter(), rect);
        ui.add_space(16.0);
        ui.label(egui::RichText::new("SeriousX").size(NAME_SIZE).strong());
        ui.add_space(8.0);
        ui.label("Loading");
        ui.add_space(4.0);
        ui.add(egui::Spinner::new());
        if let Some(detail) = detail {
            ui.add_space(8.0);
            ui.label(egui::RichText::new(detail).small());
        }
        if !progress.is_empty() {
            ui.add_space(8.0);
        }
        for line in progress {
            ui.label(egui::RichText::new(line).small().weak());
        }
    });
}
