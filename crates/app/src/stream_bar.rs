//! The bar over the video of a session started from the UI, with the
//! controls that end the session and record its video. It shows when the
//! pointer moves over the window, and hides a few seconds after it stops,
//! but never while keyboard and mouse hold the pointer for the console. It
//! stays while the field for a recording's name is open.

use std::time::{Duration, Instant};

/// How long the bar stays after the pointer last moved.
const SHOWN_FOR: Duration = Duration::from_secs(3);

/// The space between the bar and the top of the window, in points.
const MARGIN: f32 = 8.0;

/// The opacity of the bar's panel, out of 255.
const PANEL_ALPHA: u8 = 200;

/// The width of the field for a recording's name, in points.
const NAME_WIDTH: f32 = 420.0;

/// What the user asked of the bar.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum BarAction {
    /// End the session.
    EndSession,
    /// Start a recording into the file of this name, as typed.
    Record(String),
    /// Stop the recording.
    StopRecording,
}

/// The field for a recording's name, while it is open.
struct NameField {
    name: String,
    /// Why the last start failed.
    failure: Option<&'static str>,
    /// Whether the field still has to take the keyboard.
    focus: bool,
}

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
    /// The field for a recording's name, while it is open.
    field: Option<NameField>,
}

impl StreamBar {
    /// Draws the bar when it is shown, at `now`, with the pointer `held`
    /// for the console or not, and a recording running or not. Gives what
    /// the user asked. `default_name` gives the name that the field starts
    /// with.
    pub(crate) fn show(
        &mut self,
        ui: &egui::Ui,
        now: Instant,
        held: bool,
        recording: bool,
        default_name: impl FnOnce() -> String,
    ) -> Option<BarAction> {
        if ui.input(|input| input.pointer.delta() != egui::Vec2::ZERO) {
            self.moved = Some(now);
        }
        let open = self.field.is_some();
        if held || !(open || shown(self.moved, now, self.over_bar, held)) {
            self.over_bar = false;
            return None;
        }
        let mut action = None;
        let bar = egui::Area::new(egui::Id::unique("stream bar"))
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, MARGIN))
            .show(ui.ctx(), |ui| {
                egui::Frame::new()
                    .fill(egui::Color32::from_black_alpha(PANEL_ALPHA))
                    .inner_margin(6)
                    .corner_radius(4)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if ui.button("End session").clicked() {
                                action = Some(BarAction::EndSession);
                            }
                            if recording {
                                if ui.button("Stop recording").clicked() {
                                    action = Some(BarAction::StopRecording);
                                }
                            } else if ui.add_enabled(!open, egui::Button::new("Record")).clicked() {
                                self.field = Some(NameField {
                                    name: default_name(),
                                    failure: None,
                                    focus: true,
                                });
                            }
                        });
                        if let Some(field) = &mut self.field {
                            match name_field(ui, field) {
                                FieldOutcome::Start => {
                                    // The field stays until the file is made
                                    // or refused.
                                    action = Some(BarAction::Record(field.name.clone()));
                                }
                                FieldOutcome::Cancel => self.field = None,
                                FieldOutcome::Nothing => {}
                            }
                        }
                    });
            });
        self.over_bar = bar.response.contains_pointer();
        action
    }

    /// Keeps the field open with why the file could not be made.
    pub(crate) fn refused(&mut self, failure: &'static str) {
        if let Some(field) = &mut self.field {
            field.failure = Some(failure);
        }
    }

    /// Closes the field once the recording has started.
    pub(crate) fn started(&mut self) {
        self.field = None;
    }
}

/// What the user did in the name field.
enum FieldOutcome {
    Nothing,
    Start,
    Cancel,
}

/// Draws the field for a recording's name, with "Start" and "Cancel", and
/// why the last start failed. Enter starts and Escape cancels.
fn name_field(ui: &mut egui::Ui, field: &mut NameField) -> FieldOutcome {
    let mut outcome = FieldOutcome::Nothing;
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        let edit = ui.add(egui::TextEdit::singleline(&mut field.name).desired_width(NAME_WIDTH));
        if std::mem::take(&mut field.focus) {
            edit.request_focus();
        }
        // A single-line field gives up the keyboard on Enter and Escape.
        let (enter, escape) = ui.input(|input| {
            (
                input.key_pressed(egui::Key::Enter),
                input.key_pressed(egui::Key::Escape),
            )
        });
        let left = edit.lost_focus();
        if ui.button("Start").clicked() || (left && enter) {
            outcome = FieldOutcome::Start;
        }
        if ui.button("Cancel").clicked() || (left && escape) {
            outcome = FieldOutcome::Cancel;
        }
    });
    if let Some(failure) = field.failure {
        ui.label(failure);
    }
    outcome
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
