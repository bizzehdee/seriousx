use std::time::Duration;

use gilrs::{
    Axis, Button as Pad, EventType, GamepadId, Gilrs,
    ff::{BaseEffect, BaseEffectType, Effect, EffectBuilder, Repeat, Replay, Ticks},
};

use crate::{Button, GamepadState, Rumble};

/// A stick axis nearer the middle than this counts as the middle, as in the
/// reference, so that a worn stick does not drift.
const DEAD_ZONE: f32 = 0.2;

/// A trigger amount below this reads as released. With the Linux `xpad`
/// driver's range of 0 to 255, `gilrs` reads a released trigger axis 1/256
/// short of -1, an amount of 0.004.
const TRIGGER_REST: f32 = 0.01;

/// The gamepad library could not start.
#[derive(Debug, thiserror::Error)]
#[error("the gamepads could not be read: {0}")]
pub struct GamepadError(String);

/// What happened to the followed gamepad.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GamepadChange {
    Connected,
    Disconnected,
    State(GamepadState),
}

/// Which device's input to send: a controller, or keyboard and mouse.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum DeviceChoice {
    /// The first connected controller.
    #[default]
    FirstController,
    /// The first connected controller with this name, as the system reports
    /// it. None other is followed.
    Named(String),
    /// The keyboard and the mouse of the window. No controller is followed.
    KeyboardMouse,
}

impl DeviceChoice {
    /// The value of the input device setting that chooses keyboard and mouse.
    pub const KEYBOARD_MOUSE_NAME: &'static str = "keyboard and mouse";
}

/// Reads the gamepads and follows the controller that a [`DeviceChoice`]
/// names.
pub struct Gamepads {
    gilrs: Gilrs,
    choice: DeviceChoice,
    followed: Option<GamepadId>,
    /// The rumble playing now. Dropping it stops it.
    rumbling: Option<Effect>,
}

impl Gamepads {
    pub fn new(choice: DeviceChoice) -> Result<Self, GamepadError> {
        let gilrs = Gilrs::new().map_err(|error| GamepadError(error.to_string()))?;
        let mut gamepads = Self {
            gilrs,
            choice,
            followed: None,
            rumbling: None,
        };
        gamepads.follow(chosen(&gamepads.choice, gamepads.gilrs.gamepads()));
        if let (DeviceChoice::Named(name), None) = (&gamepads.choice, gamepads.followed) {
            tracing::warn!(
                input_device = %name,
                "the controller that input_device names is not connected; waiting for it"
            );
        }
        Ok(gamepads)
    }

    /// Follows `id`, or nothing, and logs the change.
    fn follow(&mut self, id: Option<GamepadId>) {
        self.followed = id;
        match id {
            Some(id) => {
                tracing::info!(gamepad = %self.gilrs.gamepad(id).name(), "gamepad followed");
            }
            None => tracing::info!("no gamepad followed"),
        }
    }

    /// Whether a gamepad is followed now.
    pub fn is_connected(&self) -> bool {
        self.followed.is_some()
    }

    /// The followed gamepad's state now.
    pub fn state(&self) -> Option<GamepadState> {
        self.followed
            .and_then(|id| self.gilrs.connected_gamepad(id))
            .map(|gamepad| state_of(&gamepad))
    }

    /// Plays `rumble` on the followed gamepad, in place of the one playing.
    /// A gamepad that cannot rumble is left alone, with a note in the log.
    pub fn rumble(&mut self, rumble: &Rumble) {
        self.rumbling = None;
        let Some(id) = self.followed else {
            return;
        };
        if rumble.is_still() {
            return;
        }
        let (strong, weak) = rumble.dual_motors();
        let millis = |duration: Duration| {
            Ticks::from_ms(duration.as_millis().min(u128::from(u32::MAX)) as u32)
        };
        let scheduling = Replay {
            after: Ticks::from_ms(0),
            play_for: millis(rumble.duration),
            with_delay: millis(rumble.delay),
        };
        let motor = |kind| BaseEffect {
            kind,
            scheduling,
            ..BaseEffect::default()
        };
        let whole = (rumble.duration + rumble.delay) * (u32::from(rumble.repeat) + 1);
        let effect = EffectBuilder::new()
            .add_effect(motor(BaseEffectType::Strong {
                magnitude: magnitude(strong),
            }))
            .add_effect(motor(BaseEffectType::Weak {
                magnitude: magnitude(weak),
            }))
            .gamepads(&[id])
            .repeat(Repeat::For(millis(whole)))
            .finish(&mut self.gilrs);
        match effect.and_then(|effect| effect.play().map(|()| effect)) {
            Ok(effect) => self.rumbling = Some(effect),
            Err(error) => tracing::debug!(%error, "the gamepad did not rumble"),
        }
    }

    /// Waits up to `timeout` for an event, and gives what it changed for
    /// the followed gamepad. Events of other gamepads change nothing.
    pub fn next_change(&mut self, timeout: Option<Duration>) -> Option<GamepadChange> {
        let event = self.gilrs.next_event_blocking(timeout)?;
        match event.event {
            EventType::Connected
                if self.followed.is_none()
                    && chosen(&self.choice, [(event.id, self.gilrs.gamepad(event.id))])
                        .is_some() =>
            {
                self.follow(Some(event.id));
                Some(GamepadChange::Connected)
            }
            EventType::Disconnected if self.followed == Some(event.id) => {
                tracing::info!("gamepad disconnected");
                let next = chosen(
                    &self.choice,
                    self.gilrs.gamepads().filter(|(id, _)| *id != event.id),
                );
                self.follow(next);
                Some(match self.followed {
                    Some(_) => GamepadChange::Connected,
                    None => GamepadChange::Disconnected,
                })
            }
            EventType::ButtonPressed(..)
            | EventType::ButtonReleased(..)
            | EventType::ButtonChanged(..)
            | EventType::AxisChanged(..)
                if self.followed == Some(event.id) =>
            {
                self.state().map(GamepadChange::State)
            }
            _ => None,
        }
    }
}

/// What a gamepad reports, as `gilrs` names it.
pub(crate) trait Reading {
    fn pressed(&self, button: Pad) -> bool;
    fn axis(&self, axis: Axis) -> f32;
    /// How far an analogue button is pressed, from 0 to 1, or `None` when
    /// the gamepad has no such button.
    fn amount(&self, button: Pad) -> Option<f32>;
    /// An axis's value from -1 to 1, or `None` until the axis has reported
    /// one.
    fn known_axis(&self, axis: Axis) -> Option<f32>;
}

impl Reading for gilrs::Gamepad<'_> {
    fn pressed(&self, button: Pad) -> bool {
        self.is_pressed(button)
    }

    fn axis(&self, axis: Axis) -> f32 {
        self.value(axis)
    }

    fn amount(&self, button: Pad) -> Option<f32> {
        self.button_code(button)
            .map(|_| self.button_data(button).map_or(0.0, |data| data.value()))
    }

    fn known_axis(&self, axis: Axis) -> Option<f32> {
        self.axis_data(axis).map(|data| data.value())
    }
}

/// Which controls a device has, as `gilrs` maps them.
pub(crate) trait Controls {
    fn has_button(&self, button: Pad) -> bool;
    fn has_axis(&self, axis: Axis) -> bool;
    /// The device's name, as the system reports it.
    fn name(&self) -> &str;
}

impl Controls for gilrs::Gamepad<'_> {
    fn has_button(&self, button: Pad) -> bool {
        self.button_code(button).is_some()
    }

    fn has_axis(&self, axis: Axis) -> bool {
        self.axis_code(axis).is_some()
    }

    fn name(&self) -> &str {
        gilrs::Gamepad::name(self)
    }
}

/// True for a controller: a device with the A button, the Start button and
/// both sticks. Some keyboards have an interface that the system lists as
/// a gamepad, with none of these (bug B3).
pub(crate) fn is_controller(device: &impl Controls) -> bool {
    device.has_button(Pad::South)
        && device.has_button(Pad::Start)
        && [
            Axis::LeftStickX,
            Axis::LeftStickY,
            Axis::RightStickX,
            Axis::RightStickY,
        ]
        .into_iter()
        .all(|axis| device.has_axis(axis))
}

/// The key of the first controller among `devices`, in their order.
pub(crate) fn first_controller<K, D: Controls>(
    devices: impl IntoIterator<Item = (K, D)>,
) -> Option<K> {
    devices
        .into_iter()
        .find(|(_, device)| is_controller(device))
        .map(|(key, _)| key)
}

/// The key of the controller that `choice` names among `devices`.
pub(crate) fn chosen<K, D: Controls>(
    choice: &DeviceChoice,
    devices: impl IntoIterator<Item = (K, D)>,
) -> Option<K> {
    match choice {
        DeviceChoice::FirstController => first_controller(devices),
        DeviceChoice::Named(name) => first_controller(
            devices
                .into_iter()
                .filter(|(_, device)| device.name() == name.as_str()),
        ),
        DeviceChoice::KeyboardMouse => None,
    }
}

/// The names of the connected controllers, in the order the system lists
/// them: the names that [`DeviceChoice::Named`] takes.
pub fn controller_names() -> Result<Vec<String>, GamepadError> {
    let gilrs = Gilrs::new().map_err(|error| GamepadError(error.to_string()))?;
    Ok(gilrs
        .gamepads()
        .filter(|(_, gamepad)| is_controller(gamepad))
        .map(|(_, gamepad)| gamepad.name().to_owned())
        .collect())
}

/// The buttons of `gilrs` and the bits they set.
const BUTTONS: [(Pad, Button); 15] = [
    (Pad::South, Button::A),
    (Pad::East, Button::B),
    (Pad::West, Button::X),
    (Pad::North, Button::Y),
    (Pad::LeftTrigger, Button::LeftShoulder),
    (Pad::RightTrigger, Button::RightShoulder),
    (Pad::Select, Button::View),
    (Pad::Start, Button::Menu),
    (Pad::Mode, Button::Nexus),
    (Pad::LeftThumb, Button::LeftThumb),
    (Pad::RightThumb, Button::RightThumb),
    (Pad::DPadUp, Button::DPadUp),
    (Pad::DPadDown, Button::DPadDown),
    (Pad::DPadLeft, Button::DPadLeft),
    (Pad::DPadRight, Button::DPadRight),
];

pub(crate) fn state_of(reading: &impl Reading) -> GamepadState {
    let mut state = GamepadState {
        left_stick: (
            dead_zone(reading.axis(Axis::LeftStickX)),
            dead_zone(reading.axis(Axis::LeftStickY)),
        ),
        right_stick: (
            dead_zone(reading.axis(Axis::RightStickX)),
            dead_zone(reading.axis(Axis::RightStickY)),
        ),
        left_trigger: trigger(reading, Pad::LeftTrigger2, Axis::LeftZ),
        right_trigger: trigger(reading, Pad::RightTrigger2, Axis::RightZ),
        ..GamepadState::default()
    };
    for (pad, button) in BUTTONS {
        state.press(button, reading.pressed(pad));
    }
    // View and Menu together stand for the guide button, which some
    // gamepads and Windows.Gaming.Input do not report.
    if state.is_pressed(Button::View) && state.is_pressed(Button::Menu) {
        state.press(Button::View, false);
        state.press(Button::Menu, false);
        state.press(Button::Nexus, true);
    }
    state
}

/// How far a trigger is pressed, from 0 to 1: from its analogue button when
/// the gamepad has one, and otherwise from its axis, which `gilrs` gives a
/// gamepad that it maps with no SDL mapping, such as the Linux `xpad`
/// driver's "Generic X-Box pad". An axis with no value yet is a trigger
/// that has not moved.
fn trigger(reading: &impl Reading, button: Pad, axis: Axis) -> f32 {
    let amount = reading.amount(button).unwrap_or_else(|| {
        reading
            .known_axis(axis)
            .map_or(0.0, |value| (value + 1.0) / 2.0)
    });
    if amount < TRIGGER_REST { 0.0 } else { amount }
}

/// A motor's strength from 0 to 1 as `gilrs`'s magnitude.
fn magnitude(strength: f32) -> u16 {
    (strength.clamp(0.0, 1.0) * f32::from(u16::MAX)) as u16
}

/// Zero inside the dead zone, and the rest rescaled to the full range.
fn dead_zone(value: f32) -> f32 {
    if value.abs() < DEAD_ZONE {
        return 0.0;
    }
    (value - value.signum() * DEAD_ZONE) / (1.0 - DEAD_ZONE)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    #[derive(Default)]
    struct Made {
        pressed: Vec<Pad>,
        axes: HashMap<Axis, f32>,
        amounts: HashMap<Pad, f32>,
        known_axes: HashMap<Axis, f32>,
    }

    impl Reading for Made {
        fn pressed(&self, button: Pad) -> bool {
            self.pressed.contains(&button)
        }

        fn axis(&self, axis: Axis) -> f32 {
            self.axes.get(&axis).copied().unwrap_or(0.0)
        }

        fn amount(&self, button: Pad) -> Option<f32> {
            self.amounts.get(&button).copied()
        }

        fn known_axis(&self, axis: Axis) -> Option<f32> {
            self.known_axes.get(&axis).copied()
        }
    }

    #[test]
    fn each_button_sets_its_bit() {
        for (pad, button) in BUTTONS {
            let reading = Made {
                pressed: vec![pad],
                ..Made::default()
            };

            assert_eq!(state_of(&reading).buttons, button as u16, "{pad:?}");
        }
    }

    #[test]
    fn view_and_menu_together_are_the_guide_button() {
        let reading = Made {
            pressed: vec![Pad::Select, Pad::Start, Pad::South],
            ..Made::default()
        };

        assert_eq!(
            state_of(&reading).buttons,
            Button::Nexus as u16 | Button::A as u16
        );
    }

    #[test]
    fn the_dead_zone_holds_the_middle_and_the_rest_is_rescaled() {
        let reading = Made {
            axes: HashMap::from([
                (Axis::LeftStickX, 0.19),
                (Axis::LeftStickY, -1.0),
                (Axis::RightStickX, 0.6),
                (Axis::RightStickY, -0.2),
            ]),
            ..Made::default()
        };

        let state = state_of(&reading);

        assert_eq!(state.left_stick, (0.0, -1.0));
        assert!((state.right_stick.0 - 0.5).abs() < 1e-6);
        assert_eq!(state.right_stick.1, 0.0);
    }

    #[test]
    fn the_triggers_are_read_as_amounts() {
        let reading = Made {
            amounts: HashMap::from([(Pad::LeftTrigger2, 0.25), (Pad::RightTrigger2, 1.0)]),
            ..Made::default()
        };

        let state = state_of(&reading);

        assert_eq!((state.left_trigger, state.right_trigger), (0.25, 1.0));
        assert_eq!(state.buttons, 0, "an analogue trigger sets no button");
    }

    #[test]
    fn the_buttons_are_read_over_the_axes_when_the_pad_has_them() {
        let reading = Made {
            amounts: HashMap::from([(Pad::LeftTrigger2, 0.0), (Pad::RightTrigger2, 0.5)]),
            known_axes: HashMap::from([(Axis::LeftZ, 1.0), (Axis::RightZ, 1.0)]),
            ..Made::default()
        };

        let state = state_of(&reading);

        assert_eq!((state.left_trigger, state.right_trigger), (0.0, 0.5));
    }

    #[test]
    fn without_trigger_buttons_the_triggers_are_read_from_the_axes() {
        let reading = Made {
            known_axes: HashMap::from([(Axis::LeftZ, 0.0), (Axis::RightZ, 1.0)]),
            ..Made::default()
        };

        let state = state_of(&reading);

        assert_eq!((state.left_trigger, state.right_trigger), (0.5, 1.0));
    }

    #[test]
    fn a_trigger_axis_with_no_value_yet_reads_as_released() {
        let state = state_of(&Made::default());

        assert_eq!((state.left_trigger, state.right_trigger), (0.0, 0.0));
    }

    #[test]
    fn a_released_trigger_axis_reads_as_released() {
        // `gilrs`'s value for a raw 0 on a 0 to 255 axis.
        let released = 1.0 / 256.0 * 2.0 - 1.0;
        let reading = Made {
            known_axes: HashMap::from([(Axis::LeftZ, released), (Axis::RightZ, -1.0)]),
            ..Made::default()
        };

        let state = state_of(&reading);

        assert_eq!((state.left_trigger, state.right_trigger), (0.0, 0.0));
    }

    /// A device with the controls that `gilrs` mapped on it.
    struct Device {
        name: &'static str,
        buttons: Vec<Pad>,
        axes: Vec<Axis>,
    }

    impl Controls for Device {
        fn has_button(&self, button: Pad) -> bool {
            self.buttons.contains(&button)
        }

        fn has_axis(&self, axis: Axis) -> bool {
            self.axes.contains(&axis)
        }

        fn name(&self) -> &str {
            self.name
        }
    }

    /// The keyboard interface of bug B3, as a probe of `gilrs` found it.
    fn keyboard_control_keys() -> Device {
        Device {
            name: "Keychron Keychron K10 Version 2 System Control",
            buttons: vec![Pad::East],
            axes: Vec::new(),
        }
    }

    fn xbox_controller() -> Device {
        named_controller("Generic X-Box pad")
    }

    fn named_controller(name: &'static str) -> Device {
        Device {
            name,
            buttons: vec![Pad::South, Pad::East, Pad::Start, Pad::Select, Pad::Mode],
            axes: vec![
                Axis::LeftStickX,
                Axis::LeftStickY,
                Axis::RightStickX,
                Axis::RightStickY,
            ],
        }
    }

    #[test]
    fn a_keyboards_control_keys_are_not_a_controller() {
        assert!(!is_controller(&keyboard_control_keys()));
    }

    #[test]
    fn an_xbox_controller_is_a_controller() {
        assert!(is_controller(&xbox_controller()));
    }

    #[test]
    fn the_first_controller_is_followed_and_not_the_first_device() {
        let devices = [(0, keyboard_control_keys()), (1, xbox_controller())];

        assert_eq!(first_controller(devices), Some(1));
    }

    #[test]
    fn a_named_choice_follows_the_controller_of_that_name() {
        let devices = [
            (0, named_controller("Other pad")),
            (1, named_controller("Generic X-Box pad")),
        ];
        let choice = DeviceChoice::Named("Generic X-Box pad".to_owned());

        assert_eq!(chosen(&choice, devices), Some(1));
    }

    #[test]
    fn a_named_choice_follows_nothing_when_no_controller_has_the_name() {
        let devices = [(0, xbox_controller())];
        let choice = DeviceChoice::Named("No such pad".to_owned());

        assert_eq!(chosen(&choice, devices), None);
    }

    #[test]
    fn keyboard_and_mouse_follow_no_controller() {
        let devices = [(0, xbox_controller())];

        assert_eq!(chosen(&DeviceChoice::KeyboardMouse, devices), None);
    }

    #[test]
    fn a_named_choice_does_not_follow_a_device_that_is_not_a_controller() {
        let devices = [(0, keyboard_control_keys())];
        let choice =
            DeviceChoice::Named("Keychron Keychron K10 Version 2 System Control".to_owned());

        assert_eq!(chosen(&choice, devices), None);
    }

    #[test]
    fn the_first_controller_choice_skips_a_keyboard() {
        let devices = [(0, keyboard_control_keys()), (1, xbox_controller())];

        assert_eq!(chosen(&DeviceChoice::FirstController, devices), Some(1));
    }
}
