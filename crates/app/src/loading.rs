//! The loading screen: the logo, what is awaited, a moving bar and the
//! stages of a session's start, shown until the console's first picture.

use std::time::Duration;

use egui::{pos2, vec2};

use crate::{logo, text, theme};

/// How often the window is redrawn while the loading screen shows, so that
/// the bar moves: about 30 times a second.
pub(crate) const REDRAW: Duration = Duration::from_millis(33);

/// The logo's width and height, in points.
const LOGO_SIZE: f32 = 128.0;
/// The bar, and the width of the stages beneath it.
const BAR: egui::Vec2 = vec2(360.0, 4.0);
/// The width of the part of the bar that moves.
const MOVING: f32 = 140.0;
/// The seconds that the moving part takes to go along the bar and back.
const ROUND: f64 = 2.4;
/// The height of everything on the screen, in points, to centre it.
const CONTENT_HEIGHT: f32 = 300.0;

/// What the loading screen says while a session starts on the console
/// `name`.
pub(crate) fn connecting_to(name: &str) -> String {
    text::loading_connecting(name)
}

/// Draws the loading screen in `ui`, with what it waits for, such as the
/// console that a session starts on, and the lines of the session's
/// `progress`.
pub(crate) fn show(ui: &mut egui::Ui, waits_for: Option<&str>, progress: &[String]) {
    ui.vertical_centered(|ui| {
        ui.add_space(((ui.available_height() - CONTENT_HEIGHT) / 2.0).max(0.0));
        let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(LOGO_SIZE), egui::Sense::hover());
        logo::paint(ui.painter(), rect);
        ui.add_space(20.0);
        ui.label(theme::semibold(
            waits_for.unwrap_or(text::loading_loading()),
            theme::TITLE,
        ));
        ui.add_space(12.0);
        show_bar(ui);
        ui.add_space(14.0);
        for line in progress {
            ui.label(theme::quiet(line));
        }
    });
}

/// Draws the bar, whose moving part is split as the logo is.
fn show_bar(ui: &mut egui::Ui) {
    let (bar, _) = ui.allocate_exact_size(BAR, egui::Sense::hover());
    let round = (ui.input(|input| input.time) / ROUND).fract() as f32;
    let along = 1.0 - (2.0 * round - 1.0).abs();
    let left = bar.left() + along * (BAR.x - MOVING);
    let middle = left + MOVING / 2.0;
    let painter = ui.painter();
    painter.rect_filled(bar, 2.0, theme::RAISED);
    for (from, to, colour) in [
        (left, middle, theme::RECORDING),
        (middle, left + MOVING, theme::ON_SMALL),
    ] {
        let part = egui::Rect::from_min_max(pos2(from, bar.top()), pos2(to, bar.bottom()));
        painter.rect_filled(part, 0.0, colour);
    }
}
