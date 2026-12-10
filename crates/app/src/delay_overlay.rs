//! The delay overlay: the meter's lines in a panel at the top left of the
//! stream.

/// The overlay's distance from the window's top left corner, in logical
/// pixels.
const MARGIN: f32 = 8.0;
/// The panel behind the text: black, mostly opaque, so that the text can be
/// read over any picture.
const PANEL_ALPHA: u8 = 190;

/// Draws `lines` in the overlay's panel. No lines: nothing is drawn.
pub(crate) fn show(ui: &egui::Ui, lines: &[String]) {
    if lines.is_empty() {
        return;
    }
    egui::Area::new(egui::Id::unique("delay overlay"))
        .fixed_pos(egui::pos2(MARGIN, MARGIN))
        // A click on the overlay is the console's, not the UI's.
        .interactable(false)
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
}
