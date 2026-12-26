//! Controller navigation of the screens outside a session (#209): the
//! first controller's D-pad or left stick moves the keyboard focus, A acts
//! and B goes back. The controller is given to egui as the keys that
//! already do this: an arrow key, or Tab when nothing has focus, Enter and
//! Escape.

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use seriousx_input::{Button, ButtonMaps, DeviceChoice, GamepadChange, GamepadState, Gamepads};
use tokio::sync::mpsc;

use crate::{
    battery::{BatteryCell, BatteryFollow},
    console_view, library_view, main_frame,
    play::GAMEPAD_POLL,
};

/// How long a direction is held before it repeats, as a keyboard does.
const REPEAT_AFTER: Duration = Duration::from_millis(400);
/// How often a held direction repeats after that.
const REPEAT_EVERY: Duration = Duration::from_millis(120);
/// How far the left stick goes before it counts as a direction, out of 1.
const STICK_DIRECTION: f32 = 0.5;

/// One step of navigation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Nav {
    Up,
    Down,
    Left,
    Right,
    /// Act on the focused control: A.
    Act,
    /// Go back: B.
    Back,
    /// Ask to turn the selected console off: X (#221).
    TurnOff,
    /// Search the library: Y (#237).
    Search,
    /// The tab to the left: LB.
    PreviousTab,
    /// The tab to the right: RB.
    NextTab,
}

/// The buttons that give a step when pressed.
const PRESSES: [(Button, Nav); 6] = [
    (Button::A, Nav::Act),
    (Button::B, Nav::Back),
    (Button::X, Nav::TurnOff),
    (Button::Y, Nav::Search),
    (Button::LeftShoulder, Nav::PreviousTab),
    (Button::RightShoulder, Nav::NextTab),
];

/// The direction `state` holds: the D-pad's, else the left stick's past
/// [`STICK_DIRECTION`] on its larger axis.
fn direction(state: &GamepadState) -> Option<Nav> {
    let pads = [
        (Button::DPadUp, Nav::Up),
        (Button::DPadDown, Nav::Down),
        (Button::DPadLeft, Nav::Left),
        (Button::DPadRight, Nav::Right),
    ];
    if let Some(&(_, nav)) = pads.iter().find(|(button, _)| state.is_pressed(*button)) {
        return Some(nav);
    }
    let (x, y) = state.left_stick;
    if x.abs().max(y.abs()) < STICK_DIRECTION {
        return None;
    }
    Some(match (x.abs() > y.abs(), x > 0.0, y > 0.0) {
        (true, true, _) => Nav::Right,
        (true, false, _) => Nav::Left,
        (false, _, true) => Nav::Up,
        (false, _, false) => Nav::Down,
    })
}

/// Turns a controller's states into steps: a direction when it starts and
/// again while it is held, and each of [`PRESSES`] when pressed.
#[derive(Debug, Default)]
pub(crate) struct NavRepeat {
    /// The direction held, and when it next repeats.
    held: Option<(Nav, Instant)>,
    /// Whether each of [`PRESSES`] was held.
    pressed: [bool; PRESSES.len()],
}

impl NavRepeat {
    /// Takes the controller's `state` at `now`. Gives the steps it starts.
    pub(crate) fn state(&mut self, state: &GamepadState, now: Instant) -> Vec<Nav> {
        let mut steps = Vec::new();
        match (direction(state), self.held) {
            (Some(nav), Some((held, _))) if nav == held => {}
            (Some(nav), _) => {
                self.held = Some((nav, now + REPEAT_AFTER));
                steps.push(nav);
            }
            (None, _) => self.held = None,
        }
        for ((button, nav), was) in PRESSES.into_iter().zip(&mut self.pressed) {
            let pressed = state.is_pressed(button);
            if pressed && !*was {
                steps.push(nav);
            }
            *was = pressed;
        }
        steps
    }

    /// The repeat of the held direction due at `now`, if one is.
    pub(crate) fn tick(&mut self, now: Instant) -> Option<Nav> {
        let (nav, at) = self.held.as_mut()?;
        if now < *at {
            return None;
        }
        *at = now + REPEAT_EVERY;
        Some(*nav)
    }

    /// Forgets what was held, as when the controller goes.
    fn reset(&mut self) {
        *self = Self::default();
    }
}

/// The key events that do `nav` in egui, with a control `focused` or not:
/// each a press and its release.
pub(crate) fn events(nav: Nav, focused: bool) -> Vec<egui::Event> {
    let key = match nav {
        // egui moves the focus in a direction only from a focused control;
        // Tab focuses the first.
        Nav::Up | Nav::Down | Nav::Left | Nav::Right if !focused => egui::Key::Tab,
        Nav::Up => egui::Key::ArrowUp,
        Nav::Down => egui::Key::ArrowDown,
        Nav::Left => egui::Key::ArrowLeft,
        Nav::Right => egui::Key::ArrowRight,
        Nav::Act => egui::Key::Enter,
        Nav::Back => egui::Key::Escape,
        Nav::TurnOff => console_view::TURN_OFF_KEY,
        Nav::Search => library_view::SEARCH_KEY,
        Nav::PreviousTab => main_frame::PREVIOUS_TAB,
        Nav::NextTab => main_frame::NEXT_TAB,
    };
    events_for_key(key)
}

/// A press of `key` and its release, as egui events.
pub(crate) fn events_for_key(key: egui::Key) -> Vec<egui::Event> {
    [true, false]
        .into_iter()
        .map(|pressed| egui::Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        })
        .collect()
}

/// The thread that reads the first controller for the screens. Dropping it
/// stops the thread within a poll.
pub(crate) struct UiPad {
    stop: Arc<AtomicBool>,
    /// A step, or none when only the controller's battery changed (#217).
    steps: mpsc::UnboundedReceiver<Option<Nav>>,
    battery: Arc<BatteryCell>,
}

impl Drop for UiPad {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        // The thread may look once more before it stops; the session's
        // controller thread sets the cell next.
        self.battery.set(None);
    }
}

impl UiPad {
    /// Starts reading the first controller, and putting its battery in
    /// `battery` (#217). When it cannot be read, the log says why and no
    /// step ever comes.
    pub(crate) fn start(battery: Arc<BatteryCell>) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let (sender, steps) = mpsc::unbounded_channel();
        let stopped = Arc::clone(&stop);
        let cell = Arc::clone(&battery);
        let started = std::thread::Builder::new()
            .name("seriousx ui pad".to_owned())
            .spawn(move || {
                let mut gamepads =
                    match Gamepads::new(DeviceChoice::FirstController, ButtonMaps::new()) {
                        Ok(gamepads) => gamepads,
                        Err(error) => {
                            tracing::warn!(%error, "the controller cannot drive the screens");
                            return;
                        }
                    };
                let mut repeat = NavRepeat::default();
                let mut follow = BatteryFollow::default();
                while !stopped.load(Ordering::Relaxed) {
                    let change = gamepads.next_change(Some(GAMEPAD_POLL));
                    let now = Instant::now();
                    if follow.follow(&cell, now, || gamepads.battery())
                        && sender.send(None).is_err()
                    {
                        return;
                    }
                    let steps = match change {
                        Some(GamepadChange::State(state)) => repeat.state(&state, now),
                        Some(GamepadChange::Disconnected) => {
                            repeat.reset();
                            Vec::new()
                        }
                        Some(GamepadChange::Connected) | None => Vec::new(),
                    };
                    for step in steps.into_iter().chain(repeat.tick(now)) {
                        if sender.send(Some(step)).is_err() {
                            return;
                        }
                    }
                }
            });
        if let Err(error) = started {
            tracing::warn!(%error, "the controller cannot drive the screens");
        }
        Self {
            stop,
            steps,
            battery,
        }
    }
}

/// The next step of `pad`, or none when only its controller's battery
/// changed, when it runs; never ends otherwise, or once its thread has
/// ended.
pub(crate) async fn next_step(pad: &mut Option<UiPad>) -> Option<Nav> {
    match pad {
        Some(pad) => match pad.steps.recv().await {
            Some(step) => step,
            None => std::future::pending().await,
        },
        None => std::future::pending().await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pressed(buttons: &[Button]) -> GamepadState {
        let mut state = GamepadState::default();
        for &button in buttons {
            state.press(button, true);
        }
        state
    }

    fn stick(x: f32, y: f32) -> GamepadState {
        GamepadState {
            left_stick: (x, y),
            ..GamepadState::default()
        }
    }

    #[test]
    fn each_button_and_stick_direction_gives_its_step_once() {
        let start = Instant::now();
        for (state, step) in [
            (pressed(&[Button::DPadUp]), Nav::Up),
            (pressed(&[Button::DPadDown]), Nav::Down),
            (pressed(&[Button::DPadLeft]), Nav::Left),
            (pressed(&[Button::DPadRight]), Nav::Right),
            (pressed(&[Button::A]), Nav::Act),
            (pressed(&[Button::B]), Nav::Back),
            (pressed(&[Button::X]), Nav::TurnOff),
            (pressed(&[Button::LeftShoulder]), Nav::PreviousTab),
            (pressed(&[Button::RightShoulder]), Nav::NextTab),
            (stick(0.0, 0.9), Nav::Up),
            (stick(0.0, -0.9), Nav::Down),
            (stick(-0.9, 0.2), Nav::Left),
            (stick(0.9, -0.2), Nav::Right),
        ] {
            let mut repeat = NavRepeat::default();

            assert_eq!(repeat.state(&state, start), [step], "{state:?}");
            assert_eq!(repeat.state(&state, start), [], "{state:?} held");
        }
    }

    #[test]
    fn the_stick_below_half_way_gives_nothing() {
        let mut repeat = NavRepeat::default();

        assert_eq!(repeat.state(&stick(0.4, -0.3), Instant::now()), []);
        assert_eq!(repeat.tick(Instant::now() + REPEAT_AFTER), None);
    }

    #[test]
    fn a_held_direction_repeats_after_400_ms_then_every_120_ms() {
        let start = Instant::now();
        let mut repeat = NavRepeat::default();
        repeat.state(&pressed(&[Button::DPadDown]), start);

        assert_eq!(repeat.tick(start + Duration::from_millis(399)), None);
        assert_eq!(repeat.tick(start + REPEAT_AFTER), Some(Nav::Down));
        assert_eq!(repeat.tick(start + Duration::from_millis(519)), None);
        assert_eq!(
            repeat.tick(start + Duration::from_millis(520)),
            Some(Nav::Down)
        );
        repeat.state(&GamepadState::default(), start + Duration::from_millis(600));
        assert_eq!(repeat.tick(start + Duration::from_secs(2)), None);
    }

    #[test]
    fn a_new_direction_or_press_starts_again() {
        let start = Instant::now();
        let mut repeat = NavRepeat::default();
        repeat.state(&pressed(&[Button::DPadDown, Button::A]), start);

        assert_eq!(
            repeat.state(&pressed(&[Button::DPadRight, Button::A]), start),
            [Nav::Right]
        );
        repeat.state(&GamepadState::default(), start);
        assert_eq!(
            repeat.state(&pressed(&[Button::DPadRight, Button::A]), start),
            [Nav::Right, Nav::Act]
        );
    }

    #[test]
    fn a_direction_from_nothing_focused_then_a_focuses_and_clicks_the_first_button() {
        let context = crate::theme::new_context();
        let mut clicked = Vec::new();
        let mut run = |events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(640.0, 480.0),
                )),
                events,
                ..egui::RawInput::default()
            };
            let mut output = context.run_ui(input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    for name in ["first", "second"] {
                        if ui.button(name).clicked() {
                            clicked.push(name);
                        }
                    }
                });
            });
            output.textures_delta.clear();
        };
        run(Vec::new());
        let focused = || context.memory(|memory| memory.focused().is_some());

        run(events(Nav::Down, focused()));
        assert!(focused());
        run(events(Nav::Act, focused()));
        run(events(Nav::Down, focused()));
        run(events(Nav::Act, focused()));

        assert_eq!(clicked, ["first", "second"]);
    }

    #[test]
    fn a_direction_is_an_arrow_key_once_a_control_has_focus_else_tab() {
        let keys = |nav, focused| -> Vec<(egui::Key, bool)> {
            events(nav, focused)
                .into_iter()
                .map(|event| match event {
                    egui::Event::Key { key, pressed, .. } => (key, pressed),
                    other => panic!("{other:?}"),
                })
                .collect()
        };

        assert_eq!(
            keys(Nav::Down, true),
            [(egui::Key::ArrowDown, true), (egui::Key::ArrowDown, false)]
        );
        assert_eq!(
            keys(Nav::Left, false),
            [(egui::Key::Tab, true), (egui::Key::Tab, false)]
        );
        assert_eq!(keys(Nav::Act, false)[0], (egui::Key::Enter, true));
        assert_eq!(keys(Nav::Back, true)[0], (egui::Key::Escape, true));
    }
}
