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
/// The height that "Cancel" adds to it.
const CANCEL_SPACE: f32 = 60.0;

/// What the loading screen says while a session starts on the console
/// `name`.
pub(crate) fn connecting_to(name: &str) -> String {
    text::loading_connecting(name)
}

/// What the loading screen says while the cloud game `name` starts (#235).
pub(crate) fn starting_in_cloud(name: &str) -> String {
    text::loading_cloud(name)
}

/// Draws the loading screen in `ui`, with what it waits for, such as the
/// console that a session starts on, and the lines of the session's
/// `progress`.
pub(crate) fn show(ui: &mut egui::Ui, waits_for: Option<&str>, progress: &[String]) {
    show_with(ui, waits_for, progress, CONTENT_HEIGHT, |_| ());
}

/// Draws the loading screen of a cloud session, which can wait long and so
/// can be left (#235). True when "Cancel" was chosen, or Escape or a
/// controller's B pressed.
pub(crate) fn show_with_cancel(
    ui: &mut egui::Ui,
    waits_for: Option<&str>,
    progress: &[String],
) -> bool {
    let height = CONTENT_HEIGHT + CANCEL_SPACE;
    let clicked = show_with(ui, waits_for, progress, height, |ui| {
        ui.add_space(20.0);
        ui.button(text::button_cancel()).clicked()
    });
    clicked || ui.input(|input| input.key_pressed(egui::Key::Escape))
}

fn show_with<R>(
    ui: &mut egui::Ui,
    waits_for: Option<&str>,
    progress: &[String],
    height: f32,
    beneath: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    ui.vertical_centered(|ui| {
        ui.add_space(((ui.available_height() - height) / 2.0).max(0.0));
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
        beneath(ui)
    })
    .inner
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        theme::testing::{click_on, frame},
        ui_pad::{Nav, events},
    };

    const WINDOW: egui::Vec2 = vec2(1280.0, 720.0);

    /// Draws the screen of a cloud session's wait with `events`. Gives the
    /// texts drawn, and whether it was left.
    fn draw(
        context: &egui::Context,
        events: Vec<egui::Event>,
    ) -> (Vec<(String, egui::Rect)>, bool) {
        let lines = [
            "Waiting for a free server".to_owned(),
            "About 3 minutes".to_owned(),
        ];
        let mut left = false;
        let texts = frame(context, WINDOW, events, |ui| {
            left |= show_with_cancel(ui, Some(&starting_in_cloud("Game One")), &lines);
        });
        (texts, left)
    }

    #[test]
    fn the_wait_shows_the_game_its_lines_and_cancel() {
        let context = theme::new_context();
        let (texts, left) = draw(&context, Vec::new());

        for wanted in [
            "Starting Game One in the cloud",
            "Waiting for a free server",
            "About 3 minutes",
            "Cancel",
        ] {
            let found = texts.iter().find(|(text, _)| text == wanted);
            let (_, rect) = found.unwrap_or_else(|| panic!("{wanted:?} is not shown"));
            assert!(egui::Rect::from_min_size(egui::Pos2::ZERO, WINDOW).contains_rect(*rect));
        }
        assert!(!left);
    }

    #[test]
    fn a_click_escape_and_the_controller_each_leave_the_wait() {
        let context = theme::new_context();
        let (texts, _) = draw(&context, Vec::new());
        assert!(draw(&context, click_on(&texts, "Cancel")).1);

        let context = theme::new_context();
        draw(&context, Vec::new());
        assert!(draw(&context, events(Nav::Back, false)).1);

        // A direction focuses "Cancel", and A presses it.
        let context = theme::new_context();
        draw(&context, Vec::new());
        assert!(!draw(&context, events(Nav::Down, false)).1);
        assert!(!draw(&context, Vec::new()).1);
        assert!(draw(&context, events(Nav::Act, true)).1);
    }
}
