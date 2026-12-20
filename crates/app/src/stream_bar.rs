//! The bar over the video of a session started from the UI, with the
//! controls that end the session, record its video, save its instant
//! replay and take a screenshot. It shows when the
//! pointer moves over the window, and hides a few seconds after it stops,
//! but never while keyboard and mouse hold the pointer for the console. It
//! stays while the field for a recording's name or the settings window is
//! open.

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
    /// Open the settings window over the video (#163).
    OpenSettings,
    /// Save the instant replay (#207).
    SaveReplay,
    /// Save a screenshot (#208).
    SaveScreenshot,
}

/// What the bar shows, and whether it shows.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct BarState {
    /// Whether keyboard and mouse hold the pointer for the console.
    pub(crate) held: bool,
    /// Whether a recording runs.
    pub(crate) recording: bool,
    /// Whether the settings window is open over the video.
    pub(crate) settings_open: bool,
    /// Whether the session keeps an instant replay (#207).
    pub(crate) replay: bool,
    /// Whether the controller drives the bar, which then stays (#210).
    pub(crate) controller: bool,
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
    /// Draws the bar when it is shown, at `now`, in `state`. Gives what
    /// the user asked. `default_name` gives the name that the field starts
    /// with.
    pub(crate) fn show(
        &mut self,
        ui: &egui::Ui,
        now: Instant,
        state: BarState,
        default_name: impl FnOnce() -> String,
    ) -> Option<BarAction> {
        let BarState {
            held,
            recording,
            settings_open,
            replay,
            controller,
        } = state;
        if ui.input(|input| input.pointer.delta() != egui::Vec2::ZERO) {
            self.moved = Some(now);
        }
        let open = self.field.is_some();
        if held
            || !(open || settings_open || controller || shown(self.moved, now, self.over_bar, held))
        {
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
                            if replay && ui.button("Save replay").clicked() {
                                action = Some(BarAction::SaveReplay);
                            }
                            if ui.button("Screenshot").clicked() {
                                action = Some(BarAction::SaveScreenshot);
                            }
                            if ui
                                .add_enabled(!settings_open, egui::Button::new("Settings"))
                                .clicked()
                            {
                                action = Some(BarAction::OpenSettings);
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

    /// Runs one frame of `bar` in a 1280 by 720 window with `events`, at
    /// `now`, in `state`. Gives what the user asked, and where each text
    /// drawn starts.
    fn frame(
        context: &egui::Context,
        bar: &mut StreamBar,
        events: Vec<egui::Event>,
        now: Instant,
        state: BarState,
    ) -> (Option<BarAction>, Vec<(String, egui::Pos2)>) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 720.0),
            )),
            events,
            ..egui::RawInput::default()
        };
        let mut action = None;
        let mut output = context.run_ui(input, |ui| {
            action = bar.show(ui, now, state, String::new);
        });
        // No painter takes the textures in a test.
        output.textures_delta.clear();
        let mut shapes: Vec<egui::Shape> = output
            .shapes
            .into_iter()
            .map(|clipped| clipped.shape)
            .collect();
        let mut texts = Vec::new();
        while let Some(shape) = shapes.pop() {
            match shape {
                egui::Shape::Vec(inner) => shapes.extend(inner),
                egui::Shape::Text(text) => {
                    texts.push((text.galley.text().to_owned(), text.pos));
                }
                _ => {}
            }
        }
        (action, texts)
    }

    fn moved(to: egui::Pos2) -> egui::Event {
        egui::Event::PointerMoved(to)
    }

    fn button(at: egui::Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }

    fn place(texts: &[(String, egui::Pos2)], wanted: &str) -> Option<egui::Pos2> {
        texts
            .iter()
            .find(|(text, _)| text == wanted)
            .map(|(_, pos)| *pos)
    }

    #[test]
    fn the_settings_button_asks_for_the_settings() {
        let context = egui::Context::default();
        let mut bar = StreamBar::default();
        let now = Instant::now();
        let state = BarState::default();
        frame(
            &context,
            &mut bar,
            vec![moved(egui::pos2(600.0, 400.0))],
            now,
            state,
        );
        // A new area is drawn from its second frame, once its size is known.
        frame(
            &context,
            &mut bar,
            vec![moved(egui::pos2(620.0, 380.0))],
            now,
            state,
        );
        let (_, texts) = frame(
            &context,
            &mut bar,
            vec![moved(egui::pos2(640.0, 360.0))],
            now,
            state,
        );
        let settings = place(&texts, "Settings").expect("the bar shows its Settings button")
            + egui::vec2(4.0, 4.0);

        frame(
            &context,
            &mut bar,
            vec![moved(settings), button(settings, true)],
            now,
            state,
        );
        let (action, _) = frame(
            &context,
            &mut bar,
            vec![button(settings, false)],
            now,
            state,
        );

        assert_eq!(action, Some(BarAction::OpenSettings));
    }

    #[test]
    fn the_replay_button_shows_only_with_the_replay_and_asks_for_a_save() {
        let context = egui::Context::default();
        let mut bar = StreamBar::default();
        let now = Instant::now();
        let without = BarState {
            settings_open: true,
            ..BarState::default()
        };
        let with = BarState {
            replay: true,
            ..without
        };
        // A new area is drawn from its second frame, once its size is known.
        frame(&context, &mut bar, Vec::new(), now, without);
        let (_, texts) = frame(&context, &mut bar, Vec::new(), now, without);
        assert!(place(&texts, "Save replay").is_none(), "{texts:?}");
        frame(&context, &mut bar, Vec::new(), now, with);
        let (_, texts) = frame(&context, &mut bar, Vec::new(), now, with);
        let save = place(&texts, "Save replay").expect("the bar shows its replay button")
            + egui::vec2(4.0, 4.0);

        frame(
            &context,
            &mut bar,
            vec![moved(save), button(save, true)],
            now,
            with,
        );
        let (action, _) = frame(&context, &mut bar, vec![button(save, false)], now, with);

        assert_eq!(action, Some(BarAction::SaveReplay));
    }

    #[test]
    fn the_screenshot_button_asks_for_a_screenshot() {
        let context = egui::Context::default();
        let mut bar = StreamBar::default();
        let now = Instant::now();
        let state = BarState {
            settings_open: true,
            ..BarState::default()
        };
        // A new area is drawn from its second frame, once its size is known.
        frame(&context, &mut bar, Vec::new(), now, state);
        let (_, texts) = frame(&context, &mut bar, Vec::new(), now, state);
        let shot = place(&texts, "Screenshot").expect("the bar shows its screenshot button")
            + egui::vec2(4.0, 4.0);

        frame(
            &context,
            &mut bar,
            vec![moved(shot), button(shot, true)],
            now,
            state,
        );
        let (action, _) = frame(&context, &mut bar, vec![button(shot, false)], now, state);

        assert_eq!(action, Some(BarAction::SaveScreenshot));
    }

    #[test]
    fn the_bar_stays_while_the_controller_drives_it() {
        let context = egui::Context::default();
        let mut bar = StreamBar::default();
        let start = Instant::now();
        let later = start + SHOWN_FOR * 2;
        let driven = BarState {
            controller: true,
            ..BarState::default()
        };

        frame(&context, &mut bar, Vec::new(), later, BarState::default());
        let (_, hidden) = frame(&context, &mut bar, Vec::new(), later, BarState::default());
        frame(&context, &mut bar, Vec::new(), later, driven);
        let (_, shown) = frame(&context, &mut bar, Vec::new(), later, driven);

        assert!(place(&hidden, "End session").is_none(), "{hidden:?}");
        assert!(place(&shown, "End session").is_some(), "{shown:?}");
    }

    #[test]
    fn the_bar_stays_while_the_settings_window_is_open() {
        let context = egui::Context::default();
        let mut bar = StreamBar::default();
        let now = Instant::now();
        let open = BarState {
            settings_open: true,
            ..BarState::default()
        };

        // A new area is drawn from its second frame, once its size is known.
        frame(&context, &mut bar, Vec::new(), now + SHOWN_FOR * 10, open);
        let (_, texts) = frame(&context, &mut bar, Vec::new(), now + SHOWN_FOR * 10, open);
        let (_, closed) = frame(
            &context,
            &mut bar,
            Vec::new(),
            now + SHOWN_FOR * 10,
            BarState::default(),
        );

        assert!(place(&texts, "End session").is_some(), "{texts:?}");
        assert!(place(&closed, "End session").is_none(), "{closed:?}");
    }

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
