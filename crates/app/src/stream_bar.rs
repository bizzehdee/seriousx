//! The bar over the video of a session started from the UI, with the
//! control that ends the session. It shows when the pointer moves over the
//! window, and hides a few seconds after it stops, but never while keyboard
//! and mouse hold the pointer for the console.

use std::time::{Duration, Instant};

/// How long the bar stays after the pointer last moved.
const SHOWN_FOR: Duration = Duration::from_secs(3);

/// The space between the bar and the top of the window, in points.
const MARGIN: f32 = 8.0;

/// The opacity of the bar's panel, out of 255.
const PANEL_ALPHA: u8 = 200;

/// Whether the bar is shown at `now`, when the pointer last moved at
/// `moved`, is over the bar or not, and is held for the console or not.
fn shown(moved: Option<Instant>, now: Instant, over_bar: bool, held: bool) -> bool {
    !held
        && (over_bar || moved.is_some_and(|moved| now.saturating_duration_since(moved) < SHOWN_FOR))
}

/// The bar's state from one frame to the next.
#[derive(Default)]
pub(crate) struct StreamBar {
    /// When the pointer last moved over the window.
    moved: Option<Instant>,
    /// Whether the pointer was over the bar in the last frame.
    over_bar: bool,
}

impl StreamBar {
    /// Draws the bar when it is shown, at `now`, with the pointer `held`
    /// for the console or not. Gives whether "End session" was clicked.
    pub(crate) fn show(&mut self, ui: &egui::Ui, now: Instant, held: bool) -> bool {
        if ui.input(|input| input.pointer.delta() != egui::Vec2::ZERO) {
            self.moved = Some(now);
        }
        if !shown(self.moved, now, self.over_bar, held) {
            self.over_bar = false;
            return false;
        }
        let mut clicked = false;
        let bar = egui::Area::new(egui::Id::unique("stream bar"))
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, MARGIN))
            .show(ui.ctx(), |ui| {
                egui::Frame::new()
                    .fill(egui::Color32::from_black_alpha(PANEL_ALPHA))
                    .inner_margin(6)
                    .corner_radius(4)
                    .show(ui, |ui| {
                        clicked = ui.button("End session").clicked();
                    });
            });
        self.over_bar = bar.response.contains_pointer();
        clicked
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_shows_after_a_move_and_hides_after_the_time() {
        let moved = Instant::now();

        assert!(shown(Some(moved), moved, false, false));
        assert!(shown(Some(moved), moved + SHOWN_FOR / 2, false, false));
        assert!(!shown(Some(moved), moved + SHOWN_FOR, false, false));
    }

    #[test]
    fn the_bar_is_hidden_before_any_move() {
        assert!(!shown(None, Instant::now(), false, false));
    }

    #[test]
    fn the_bar_stays_while_the_pointer_is_over_it() {
        let moved = Instant::now();

        assert!(shown(Some(moved), moved + SHOWN_FOR * 10, true, false));
    }

    #[test]
    fn the_bar_never_shows_while_the_pointer_is_held() {
        let moved = Instant::now();

        assert!(!shown(Some(moved), moved, false, true));
        assert!(!shown(Some(moved), moved, true, true));
    }
}
