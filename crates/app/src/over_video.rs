//! A window of the client over the video of a session: the library (#212)
//! and the achievements (#260).

use egui::{Align, Layout, vec2};

use crate::{settings_screen, text, theme};

/// The shares of the window's width and height that it takes at most.
const SHARE: egui::Vec2 = vec2(0.8, 0.8);

/// Draws the window `id`, with what `heading` draws beside "Close", and
/// `contents` beneath. Gives what `contents` gives, and whether the user
/// closed it: with "Close", Escape, or B on a controller.
pub(crate) fn show<T>(
    ui: &egui::Ui,
    id: &str,
    heading: impl FnOnce(&mut egui::Ui),
    contents: impl FnOnce(&mut egui::Ui) -> T,
) -> (T, bool) {
    let context = ui.ctx().clone();
    let size = context.content_rect().size() * SHARE;
    egui::Area::new(egui::Id::unique(id))
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(&context, |ui| {
            theme::over_video()
                .inner_margin(24)
                .show(ui, |ui| {
                    let mut closed = settings_screen::back_pressed(ui);
                    ui.set_min_width(size.x);
                    ui.set_max_size(size);
                    ui.horizontal(|ui| {
                        heading(ui);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            closed |= ui.button(text::button_close()).clicked();
                        });
                    });
                    ui.add_space(14.0);
                    (contents(ui), closed)
                })
                .inner
        })
        .inner
}
