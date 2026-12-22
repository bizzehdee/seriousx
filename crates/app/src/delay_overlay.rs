//! The delay overlay: the meter's lines in a panel at the top left of the
//! stream, beneath the stream bar while that shows.

use crate::{stream_bar, theme};

/// The overlay's distance from the window's left side, in points.
const MARGIN: f32 = 8.0;

/// Draws `lines` in the overlay's panel. No lines: nothing is drawn.
pub(crate) fn show(ui: &egui::Ui, lines: &[String]) {
    if lines.is_empty() {
        return;
    }
    egui::Area::new(egui::Id::unique("delay overlay"))
        .fixed_pos(egui::pos2(MARGIN, stream_bar::free_from(ui.ctx())))
        // A click on the overlay is the console's, not the UI's.
        .interactable(false)
        .show(ui.ctx(), |ui| {
            theme::over_video().show(ui, |ui| {
                for line in lines {
                    ui.add(egui::Label::new(egui::RichText::new(line).monospace()).extend());
                }
            });
        });
}
