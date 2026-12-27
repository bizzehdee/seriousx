//! The bar over the video of a session started from the UI, with the
//! controls that end the session, record its video, save its instant
//! replay, take a screenshot, and set the sound's mute and volume. It shows when the
//! pointer moves over the window or a finger touches it, and hides a few seconds after it stops,
//! but never while keyboard and mouse hold the pointer for the console. It
//! stays while the field for a recording's name or the settings window is
//! open.

use std::time::{Duration, Instant};

use crate::{phone, text, theme};

/// How long the bar stays after the pointer last moved.
const SHOWN_FOR: Duration = Duration::from_secs(3);

/// The space between the bar and the top of the window, in points.
const MARGIN: f32 = 8.0;

/// The width from which the window has room for wider buttons.
const WIDE: f32 = 1240.0;

/// The width of the field for a recording's name, in points.
const NAME_WIDTH: f32 = 420.0;

/// The width of the volume's slider, in points.
const VOLUME_WIDTH: f32 = 100.0;

/// Where the bar keeps its lower edge for the panels beneath it.
fn edge_id() -> egui::Id {
    egui::Id::unique("stream bar edge")
}

/// How far from the top of the window the panels in its corners start:
/// beneath the bar, as it was last drawn, while it shows.
pub(crate) fn free_from(context: &egui::Context) -> f32 {
    context
        .data(|data| data.get_temp::<f32>(edge_id()))
        .map_or(MARGIN, |edge| edge + MARGIN)
}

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
    /// Open the library over the video (#212).
    OpenLibrary,
    /// Open the achievements of the game over the video (#260).
    OpenAchievements,
    /// Save the instant replay (#207).
    SaveReplay,
    /// Save a screenshot (#208).
    SaveScreenshot,
    /// Switch the sound's mute (#215).
    ToggleMute,
    /// Play the sound at `percent` from now on (#215), and store it when
    /// `store`: the slider was let go, or moved by a key or the controller.
    Volume { percent: u8, store: bool },
}

/// What the bar shows, and whether it shows.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct BarState<'a> {
    /// Whether keyboard and mouse hold the pointer for the console.
    pub(crate) held: bool,
    /// Whether a recording runs.
    pub(crate) recording: bool,
    /// Whether the settings window is open over the video.
    pub(crate) settings_open: bool,
    /// Whether the session is in the cloud, where the bar has no "Library":
    /// it starts games on a console (#237).
    pub(crate) cloud: bool,
    /// Whether a game runs, whose achievements can be shown (#260).
    pub(crate) game: bool,
    /// Whether the session keeps an instant replay (#207).
    pub(crate) replay: bool,
    /// Whether the controller drives the bar, which then stays (#210).
    pub(crate) controller: bool,
    /// The volume in percent, and whether the sound is muted (#215).
    pub(crate) volume: u8,
    pub(crate) muted: bool,
    /// The session's controller's battery, as text, when it is known
    /// (#217).
    pub(crate) battery: Option<&'a str>,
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

/// Whether the user moved the pointer, or touched the window: a finger does
/// not move there first. A phone's Back button, which is Escape here, asks
/// too (#267).
fn asks_for_bar(input: &egui::InputState) -> bool {
    input.pointer.delta() != egui::Vec2::ZERO
        || input.pointer.any_pressed()
        || (phone::IS_PHONE && input.key_pressed(egui::Key::Escape))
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
        state: BarState<'_>,
        default_name: impl FnOnce() -> String,
    ) -> Option<BarAction> {
        let BarState {
            held,
            recording,
            settings_open,
            cloud,
            game,
            replay,
            controller,
            volume,
            muted,
            battery,
        } = state;
        if ui.input(asks_for_bar) {
            self.moved = Some(now);
        }
        let open = self.field.is_some();
        if held
            || !(open || settings_open || controller || shown(self.moved, now, self.over_bar, held))
        {
            self.over_bar = false;
            ui.data_mut(|data| data.remove::<f32>(edge_id()));
            return None;
        }
        let mut action = None;
        let bar = egui::Area::new(egui::Id::unique("stream bar"))
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, MARGIN))
            .show(ui.ctx(), |ui| {
                // On a narrow window the buttons are closer.
                if ui.ctx().content_rect().width() < WIDE {
                    ui.spacing_mut().button_padding.x = 10.0;
                    ui.spacing_mut().item_spacing.x = 6.0;
                } else {
                    ui.spacing_mut().button_padding.x = 14.0;
                    ui.spacing_mut().item_spacing.x = 10.0;
                }
                let frame = theme::over_video();
                let sides = 2.0 * MARGIN + frame.total_margin().sum().x;
                frame.show(ui, |ui| {
                    // A second row takes what has no room, as a language
                    // with longer words needs (#243).
                    ui.set_max_width(ui.ctx().content_rect().width() - sides);
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .add(theme::danger_button(text::bar_end_session()))
                            .clicked()
                        {
                            action = Some(BarAction::EndSession);
                        }
                        if recording {
                            if ui.button(text::bar_stop_recording()).clicked() {
                                action = Some(BarAction::StopRecording);
                            }
                        } else if ui
                            .add_enabled(!open, egui::Button::new(text::bar_record()))
                            .clicked()
                        {
                            self.field = Some(NameField {
                                name: default_name(),
                                failure: None,
                                focus: true,
                            });
                        }
                        if replay && ui.button(text::bar_save_replay()).clicked() {
                            action = Some(BarAction::SaveReplay);
                        }
                        if ui.button(text::bar_screenshot()).clicked() {
                            action = Some(BarAction::SaveScreenshot);
                        }
                        if ui
                            .button(if muted {
                                text::bar_unmute()
                            } else {
                                text::bar_mute()
                            })
                            .clicked()
                        {
                            action = Some(BarAction::ToggleMute);
                        }
                        if let Some(volume) = volume_slider(ui, volume) {
                            action = Some(volume);
                        }
                        if !cloud
                            && ui
                                .add_enabled(!settings_open, egui::Button::new(text::bar_library()))
                                .clicked()
                        {
                            action = Some(BarAction::OpenLibrary);
                        }
                        if game
                            && ui
                                .add_enabled(
                                    !settings_open,
                                    egui::Button::new(text::bar_achievements()),
                                )
                                .clicked()
                        {
                            action = Some(BarAction::OpenAchievements);
                        }
                        if ui
                            .add_enabled(!settings_open, egui::Button::new(text::bar_settings()))
                            .clicked()
                        {
                            action = Some(BarAction::OpenSettings);
                        }
                        if let Some(battery) = battery {
                            // Whole on the next row, not wrapped within.
                            ui.add(egui::Label::new(battery).extend());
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
        ui.data_mut(|data| data.insert_temp(edge_id(), bar.response.rect.bottom()));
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

/// Draws the volume's slider at `percent`. Gives the volume the user set,
/// if any.
fn volume_slider(ui: &mut egui::Ui, mut percent: u8) -> Option<BarAction> {
    ui.spacing_mut().slider_width = VOLUME_WIDTH;
    let slider =
        theme::slider(ui, &mut percent, 0..=100, 1.0, " %").on_hover_text(text::bar_volume());
    let store = slider.drag_stopped() || (slider.changed() && !slider.dragged());
    (slider.changed() || store).then_some(BarAction::Volume { percent, store })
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
        if ui.add(theme::main_button(text::bar_start())).clicked() || (left && enter) {
            outcome = FieldOutcome::Start;
        }
        if ui.button(text::button_cancel()).clicked() || (left && escape) {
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
        state: BarState<'_>,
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
    fn a_press_on_the_bars_background_shows_nothing() {
        let mut bar = StreamBar::default();
        // The bar stays while the settings are open.
        let state = BarState {
            settings_open: true,
            ..BarState::default()
        };
        let now = Instant::now();

        crate::theme::testing::only_controls_look_pressed(egui::vec2(1280.0, 720.0), |ui| {
            bar.show(ui, now, state, String::new);
        });
    }

    #[test]
    fn a_touch_shows_the_bar_though_nothing_moved() {
        let context = crate::theme::new_context();
        let mut bar = StreamBar::default();
        let now = Instant::now();
        let at = egui::pos2(600.0, 400.0);
        // As `egui-winit` gives a finger: a press where no pointer was, and
        // the pointer gone with it.
        let touch = vec![moved(at), button(at, true)];
        let lifted = vec![button(at, false), egui::Event::PointerGone];

        frame(&context, &mut bar, touch, now, BarState::default());
        frame(&context, &mut bar, lifted, now, BarState::default());
        let (_, texts) = frame(&context, &mut bar, Vec::new(), now, BarState::default());

        assert!(place(&texts, "End session").is_some(), "{texts:?}");
    }

    #[test]
    fn the_settings_button_asks_for_the_settings() {
        let context = crate::theme::new_context();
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
        let context = crate::theme::new_context();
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
        let context = crate::theme::new_context();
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
    fn a_session_in_the_cloud_has_no_library_button() {
        for cloud in [false, true] {
            let context = theme::new_context();
            let mut bar = StreamBar::default();
            let mut draw = || {
                let size = egui::vec2(1280.0, 720.0);
                theme::testing::frame(&context, size, Vec::new(), |ui| {
                    let state = BarState {
                        controller: true,
                        cloud,
                        game: cloud,
                        ..BarState::default()
                    };
                    bar.show(ui, Instant::now(), state, String::new);
                })
            };
            // A new area is drawn from its second frame.
            draw();
            let texts = draw();
            assert_eq!(
                texts.iter().any(|(text, _)| text == "Library"),
                !cloud,
                "{texts:?}"
            );
            assert_eq!(
                texts.iter().any(|(text, _)| text == "Achievements"),
                cloud,
                "only while a game runs: {texts:?}"
            );
        }
    }

    #[test]
    fn the_library_button_opens_the_library_unless_a_window_is_open() {
        let context = crate::theme::new_context();
        let mut bar = StreamBar::default();
        let now = Instant::now();
        let state = BarState {
            controller: true,
            ..BarState::default()
        };
        // A new area is drawn from its second frame, once its size is known.
        frame(&context, &mut bar, Vec::new(), now, state);
        let (_, texts) = frame(&context, &mut bar, Vec::new(), now, state);
        let library = place(&texts, "Library").expect("the bar shows its Library button")
            + egui::vec2(4.0, 4.0);
        frame(
            &context,
            &mut bar,
            vec![moved(library), button(library, true)],
            now,
            state,
        );
        let (action, _) = frame(&context, &mut bar, vec![button(library, false)], now, state);
        assert_eq!(action, Some(BarAction::OpenLibrary));

        let open = BarState {
            settings_open: true,
            ..state
        };
        frame(
            &context,
            &mut bar,
            vec![moved(library), button(library, true)],
            now,
            open,
        );
        let (action, _) = frame(&context, &mut bar, vec![button(library, false)], now, open);
        assert_eq!(action, None);
    }

    #[test]
    fn the_bar_shows_the_controllers_battery_when_it_is_known() {
        let context = crate::theme::new_context();
        let mut bar = StreamBar::default();
        let now = Instant::now();
        let without = BarState {
            settings_open: true,
            ..BarState::default()
        };
        let with = BarState {
            battery: Some("Controller 60 %"),
            ..without
        };
        frame(&context, &mut bar, Vec::new(), now, without);
        let (_, texts) = frame(&context, &mut bar, Vec::new(), now, without);
        assert!(place(&texts, "Controller 60 %").is_none());

        let (_, texts) = frame(&context, &mut bar, Vec::new(), now, with);

        assert!(place(&texts, "Controller 60 %").is_some(), "{texts:?}");
    }

    #[test]
    fn the_mute_button_switches_the_mute_and_reads_unmute_while_muted() {
        let context = crate::theme::new_context();
        let mut bar = StreamBar::default();
        let now = Instant::now();
        let state = BarState {
            settings_open: true,
            volume: 100,
            ..BarState::default()
        };
        frame(&context, &mut bar, Vec::new(), now, state);
        let (_, texts) = frame(&context, &mut bar, Vec::new(), now, state);
        let mute =
            place(&texts, "Mute").expect("the bar shows its mute button") + egui::vec2(4.0, 4.0);
        assert!(place(&texts, "Unmute").is_none());

        frame(
            &context,
            &mut bar,
            vec![moved(mute), button(mute, true)],
            now,
            state,
        );
        let (action, _) = frame(&context, &mut bar, vec![button(mute, false)], now, state);
        assert_eq!(action, Some(BarAction::ToggleMute));

        let muted = BarState {
            muted: true,
            ..state
        };
        let (_, texts) = frame(&context, &mut bar, Vec::new(), now, muted);
        assert!(place(&texts, "Unmute").is_some(), "{texts:?}");
    }

    #[test]
    fn the_volume_slider_sets_the_volume_and_stores_it_when_let_go() {
        let context = crate::theme::new_context();
        let mut bar = StreamBar::default();
        let now = Instant::now();
        let state = BarState {
            settings_open: true,
            volume: 100,
            ..BarState::default()
        };
        frame(&context, &mut bar, Vec::new(), now, state);
        let (_, texts) = frame(&context, &mut bar, Vec::new(), now, state);
        let value = place(&texts, "100").expect("the bar shows the volume");
        // Near the left end of the slider, which is left of its value.
        let low = value + egui::vec2(-VOLUME_WIDTH, 6.0);

        let (pressed, _) = frame(
            &context,
            &mut bar,
            vec![moved(low), button(low, true)],
            now,
            state,
        );
        let Some(BarAction::Volume { percent, store }) = pressed else {
            panic!("no volume while pressed: {pressed:?}");
        };
        assert!(percent < 50, "{percent}");
        assert!(!store, "not stored while held");
        let lowered = BarState {
            volume: percent,
            ..state
        };
        // The bar, centred, moves as the value's text narrows, so the
        // pointer's place on the slider moves too on the release.
        let (released, _) = frame(&context, &mut bar, vec![button(low, false)], now, lowered);
        let Some(BarAction::Volume { percent, store }) = released else {
            panic!("no volume on the release: {released:?}");
        };
        assert!(percent < 50, "{percent}");
        assert!(store, "stored when let go");
    }

    #[test]
    fn the_bar_stays_while_the_controller_drives_it() {
        let context = crate::theme::new_context();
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
        let context = crate::theme::new_context();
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
