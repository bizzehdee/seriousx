//! The controllers, read through the project's own backend,
//! `seriousx-controllers-native` (phase 11), and turned into the state the
//! console is sent.

use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

use seriousx_controllers_native::{
    Battery, Buttons, Controller, ControllerId, Event, Motors, NativeControllers, Reading,
    Rumble as NativeRumble, RumbleReach,
};

use crate::{
    Button, ButtonMap, ButtonMaps, DeviceChoice, GamepadChange, GamepadError, GamepadState, Rumble,
    gamepads::{TRIGGER_REST, dead_zone},
};

/// The native backend's buttons and the console buttons they are.
const BUTTONS: [(Buttons, Button); 15] = [
    (Buttons::A, Button::A),
    (Buttons::B, Button::B),
    (Buttons::X, Button::X),
    (Buttons::Y, Button::Y),
    (Buttons::LEFT_SHOULDER, Button::LeftShoulder),
    (Buttons::RIGHT_SHOULDER, Button::RightShoulder),
    (Buttons::VIEW, Button::View),
    (Buttons::MENU, Button::Menu),
    (Buttons::GUIDE, Button::Nexus),
    (Buttons::LEFT_STICK, Button::LeftThumb),
    (Buttons::RIGHT_STICK, Button::RightThumb),
    (Buttons::DPAD_UP, Button::DPadUp),
    (Buttons::DPAD_DOWN, Button::DPadDown),
    (Buttons::DPAD_LEFT, Button::DPadLeft),
    (Buttons::DPAD_RIGHT, Button::DPadRight),
];

/// How long `names` waits for the backend to report the controllers it
/// finds at its start: Windows.Gaming.Input lists them after 0.2 to
/// 0.3 seconds (T145).
const LISTING: Duration = Duration::from_millis(600);

/// The state that the console is sent for `reading`, through `map`, with the
/// dead zone and the trigger rest, and View and Menu together standing for
/// the guide button.
pub(crate) fn state_of(reading: &Reading, map: &ButtonMap) -> GamepadState {
    let trigger = |amount: f32| if amount < TRIGGER_REST { 0.0 } else { amount };
    let mut state = GamepadState {
        left_stick: (
            dead_zone(reading.left_stick.0),
            dead_zone(reading.left_stick.1),
        ),
        right_stick: (
            dead_zone(reading.right_stick.0),
            dead_zone(reading.right_stick.1),
        ),
        left_trigger: trigger(reading.left_trigger),
        right_trigger: trigger(reading.right_trigger),
        ..GamepadState::default()
    };
    for (native, button) in BUTTONS {
        if let (true, Some(sent)) = (reading.buttons.contains(native), map.sends(button)) {
            state.press(sent, true);
        }
    }
    if state.is_pressed(Button::View) && state.is_pressed(Button::Menu) {
        state.press(Button::View, false);
        state.press(Button::Menu, false);
        state.press(Button::Nexus, true);
    }
    state
}

/// The console's rumble as the backend plays it: all four motors, on for
/// its duration and off for its delay, once and then `repeat` times more.
pub(crate) fn native_rumble(rumble: &Rumble) -> NativeRumble {
    NativeRumble {
        motors: Motors {
            left: rumble.left_motor,
            right: rumble.right_motor,
            left_trigger: rumble.left_trigger_motor,
            right_trigger: rumble.right_trigger_motor,
        },
        on: rumble.duration,
        off: rumble.delay,
        times: if [
            rumble.left_motor,
            rumble.right_motor,
            rumble.left_trigger_motor,
            rumble.right_trigger_motor,
        ]
        .iter()
        .all(|motor| *motor <= 0.0)
        {
            0
        } else {
            u16::from(rumble.repeat) + 1
        },
    }
}

/// The controller button first pressed between two readings, before any
/// mapping.
fn first_press(before: &Reading, after: &Reading) -> Option<Button> {
    BUTTONS
        .into_iter()
        .find(|(native, _)| after.buttons.contains(*native) && !before.buttons.contains(*native))
        .map(|(_, button)| button)
}

/// The mapping of the controller `id`, by its name among `names`, in
/// `maps`; the default when it has none or nothing is followed.
fn map_of(
    maps: &ButtonMaps,
    names: &[(ControllerId, String)],
    id: Option<ControllerId>,
) -> ButtonMap {
    id.and_then(|id| names.iter().find(|(known, _)| *known == id))
        .and_then(|(_, name)| maps.get(name).copied())
        .unwrap_or_default()
}

/// The battery of `followed` among the controllers `listed` (#217).
fn battery_in(followed: Option<ControllerId>, listed: &[Controller]) -> Option<Battery> {
    let followed = followed?;
    listed
        .iter()
        .find(|controller| controller.id == followed)
        .and_then(|controller| controller.battery)
}

/// Whether a controller named `name` is the one `choice` names.
fn is_chosen(choice: &DeviceChoice, name: &str) -> bool {
    match choice {
        DeviceChoice::FirstController => true,
        DeviceChoice::Named(wanted) => wanted == name,
        DeviceChoice::KeyboardMouse | DeviceChoice::VirtualPad => false,
    }
}

/// Reads the controllers through the native backend and follows the one
/// that a [`DeviceChoice`] names.
pub struct Gamepads {
    native: NativeControllers,
    choice: DeviceChoice,
    /// The connected controllers' names, in the order they connected.
    names: Vec<(ControllerId, String)>,
    readings: HashMap<ControllerId, Reading>,
    followed: Option<ControllerId>,
    maps: ButtonMaps,
    map: ButtonMap,
}

impl Gamepads {
    /// Follows the controller that `choice` names, with its mapping in
    /// `maps`.
    pub fn new(choice: DeviceChoice, maps: ButtonMaps) -> Result<Self, GamepadError> {
        let native = NativeControllers::new().map_err(|error| GamepadError(error.to_string()))?;
        Ok(Self {
            native,
            choice,
            names: Vec::new(),
            readings: HashMap::new(),
            followed: None,
            maps,
            map: ButtonMap::default(),
        })
    }

    fn follow(&mut self, id: Option<ControllerId>) {
        self.followed = id;
        self.map = map_of(&self.maps, &self.names, id);
        match id.and_then(|id| self.names.iter().find(|(known, _)| *known == id)) {
            Some((_, name)) => {
                tracing::info!(
                    gamepad = %name,
                    remapped = !self.map.is_default(),
                    "gamepad followed"
                );
            }
            None => tracing::info!("no gamepad followed"),
        }
    }

    /// Follows the mappings `maps` from now on, as a game's profile asks
    /// (#214). Gives the followed gamepad's state through its new mapping.
    pub fn set_maps(&mut self, maps: ButtonMaps) -> Option<GamepadState> {
        self.maps = maps;
        self.follow(self.followed);
        self.state()
    }

    /// Whether a gamepad is followed now.
    pub fn is_connected(&self) -> bool {
        self.followed.is_some()
    }

    /// The followed gamepad's state now.
    pub fn state(&self) -> Option<GamepadState> {
        let id = self.followed?;
        let reading = self.readings.get(&id).copied().unwrap_or_default();
        Some(state_of(&reading, &self.map))
    }

    /// The followed gamepad's battery, when the system reports one (#217).
    pub fn battery(&self) -> Option<Battery> {
        battery_in(self.followed, &self.native.controllers())
    }

    /// The motors of the followed gamepad that a rumble reaches; none when
    /// no gamepad is followed (#230).
    pub fn rumble_reach(&self) -> Option<RumbleReach> {
        let followed = self.followed?;
        self.native
            .controllers()
            .iter()
            .find(|controller| controller.id == followed)
            .map(|controller| controller.reach)
    }

    /// Plays `rumble` on the followed gamepad, in place of the one playing.
    pub fn rumble(&mut self, rumble: &Rumble) {
        if let Some(id) = self.followed {
            self.native.rumble(id, native_rumble(rumble));
        }
    }

    /// Takes one event and gives what it changed for the followed controller,
    /// with the reading before it.
    fn take(&mut self, event: Event) -> (Option<GamepadChange>, Option<(Reading, Reading)>) {
        match event {
            Event::Connected(controller) => {
                let chosen = is_chosen(&self.choice, &controller.name);
                self.names.push((controller.id, controller.name));
                if self.followed.is_none() && chosen {
                    self.follow(Some(controller.id));
                    return (Some(GamepadChange::Connected), None);
                }
                (None, None)
            }
            Event::Disconnected(id) => {
                self.names.retain(|(known, _)| *known != id);
                self.readings.remove(&id);
                if self.followed != Some(id) {
                    return (None, None);
                }
                tracing::info!("gamepad disconnected");
                let next = self
                    .names
                    .iter()
                    .find(|(_, name)| is_chosen(&self.choice, name))
                    .map(|(id, _)| *id);
                self.follow(next);
                let change = match self.followed {
                    Some(_) => GamepadChange::Connected,
                    None => GamepadChange::Disconnected,
                };
                (Some(change), None)
            }
            Event::Changed(id, reading) => {
                let before = self.readings.insert(id, reading).unwrap_or_default();
                if self.followed != Some(id) {
                    return (None, None);
                }
                (
                    self.state().map(GamepadChange::State),
                    Some((before, reading)),
                )
            }
        }
    }

    /// Waits up to `timeout` for an event, and gives what it changed for
    /// the followed gamepad.
    pub fn next_change(&mut self, timeout: Option<Duration>) -> Option<GamepadChange> {
        let event = self.native.next_event(timeout)?;
        self.take(event).0
    }

    /// Waits up to `timeout` for an event, and gives the controller button
    /// that it pressed on the followed controller, before any mapping.
    pub fn next_press(&mut self, timeout: Option<Duration>) -> Option<Button> {
        let event = self.native.next_event(timeout)?;
        let (_, readings) = self.take(event);
        readings.and_then(|(before, after)| first_press(&before, &after))
    }
}

/// The names of the connected controllers, after the backend has had time
/// to list them: the names that [`DeviceChoice::Named`] takes.
pub fn controller_names() -> Result<Vec<String>, GamepadError> {
    let mut native = NativeControllers::new().map_err(|error| GamepadError(error.to_string()))?;
    let mut names = Vec::new();
    let until = Instant::now() + LISTING;
    while let Some(left) = until.checked_duration_since(Instant::now()) {
        match native.next_event(Some(left)) {
            Some(Event::Connected(controller)) => names.push(controller.name),
            Some(_) => {}
            None => break,
        }
    }
    Ok(names)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reading(buttons: &[Buttons]) -> Reading {
        let mut reading = Reading::default();
        for button in buttons {
            reading.buttons.set(*button, true);
        }
        reading
    }

    #[test]
    fn new_mappings_change_the_state_of_a_held_button() {
        let names = vec![(ControllerId(1), "Pad A".to_owned())];
        let held = reading(&[Buttons::A]);
        let before = map_of(&ButtonMaps::new(), &names, Some(ControllerId(1)));
        let mut swapped = ButtonMap::default();
        swapped.set(Button::A, Some(Button::B));
        let maps = ButtonMaps::from([("Pad A".to_owned(), swapped)]);

        let after = map_of(&maps, &names, Some(ControllerId(1)));

        assert!(state_of(&held, &before).is_pressed(Button::A));
        let state = state_of(&held, &after);
        assert!(state.is_pressed(Button::B) && !state.is_pressed(Button::A));
        assert_eq!(map_of(&maps, &names, None), ButtonMap::default());
    }

    #[test]
    fn the_battery_is_the_followed_controllers() {
        let listed = [
            Controller {
                reach: RumbleReach::default(),
                id: ControllerId(1),
                name: "Pad A".to_owned(),
                battery: Some(Battery::Percent(80)),
            },
            Controller {
                reach: RumbleReach::default(),
                id: ControllerId(2),
                name: "Pad B".to_owned(),
                battery: None,
            },
        ];

        assert_eq!(
            battery_in(Some(ControllerId(1)), &listed),
            Some(Battery::Percent(80))
        );
        assert_eq!(battery_in(Some(ControllerId(2)), &listed), None);
        assert_eq!(battery_in(Some(ControllerId(3)), &listed), None);
        assert_eq!(battery_in(None, &listed), None);
    }

    #[test]
    fn a_reading_becomes_the_state_the_console_is_sent() {
        let mut held = reading(&[Buttons::A, Buttons::DPAD_LEFT, Buttons::GUIDE]);
        held.left_stick = (0.1, 1.0);
        held.right_stick = (-1.0, 0.0);
        held.left_trigger = 0.005;
        held.right_trigger = 0.5;

        let state = state_of(&held, &ButtonMap::default());

        assert!(state.is_pressed(Button::A));
        assert!(state.is_pressed(Button::DPadLeft));
        assert!(state.is_pressed(Button::Nexus));
        assert!(!state.is_pressed(Button::B));
        assert_eq!(state.left_stick, (0.0, 1.0));
        assert_eq!(state.right_stick, (-1.0, 0.0));
        assert_eq!(state.left_trigger, 0.0);
        assert_eq!(state.right_trigger, 0.5);
    }

    #[test]
    fn the_button_map_and_view_with_menu_apply() {
        let mut map = ButtonMap::default();
        map.set(Button::X, Some(Button::Y));
        map.set(Button::Y, Some(Button::X));

        let swapped = state_of(&reading(&[Buttons::X]), &map);
        let guide = state_of(&reading(&[Buttons::VIEW, Buttons::MENU]), &map);

        assert!(swapped.is_pressed(Button::Y) && !swapped.is_pressed(Button::X));
        assert!(guide.is_pressed(Button::Nexus));
        assert!(!guide.is_pressed(Button::View) && !guide.is_pressed(Button::Menu));
    }

    #[test]
    fn all_four_motors_pass_through_and_a_still_rumble_stops() {
        let rumble = Rumble {
            gamepad_index: 0,
            left_motor: 0.5,
            right_motor: 0.25,
            left_trigger_motor: 1.0,
            right_trigger_motor: 0.75,
            duration: Duration::from_millis(100),
            delay: Duration::from_millis(20),
            repeat: 2,
        };

        let native = native_rumble(&rumble);

        assert_eq!(
            native.motors,
            Motors {
                left: 0.5,
                right: 0.25,
                left_trigger: 1.0,
                right_trigger: 0.75,
            }
        );
        assert_eq!(
            (native.on, native.off, native.times),
            (Duration::from_millis(100), Duration::from_millis(20), 3)
        );
        let still = Rumble {
            left_motor: 0.0,
            right_motor: 0.0,
            left_trigger_motor: 0.0,
            right_trigger_motor: 0.0,
            ..rumble
        };
        assert_eq!(native_rumble(&still).times, 0);
    }

    #[test]
    fn a_press_is_found_between_two_readings() {
        let before = reading(&[Buttons::A]);
        let after = reading(&[Buttons::A, Buttons::GUIDE]);

        assert_eq!(first_press(&before, &after), Some(Button::Nexus));
        assert_eq!(first_press(&after, &before), None);
    }

    #[test]
    fn the_choice_names_the_controller() {
        assert!(is_chosen(&DeviceChoice::FirstController, "Pad"));
        assert!(is_chosen(&DeviceChoice::Named("Pad".to_owned()), "Pad"));
        assert!(!is_chosen(&DeviceChoice::Named("Pad".to_owned()), "Other"));
        assert!(!is_chosen(&DeviceChoice::KeyboardMouse, "Pad"));
        assert!(!is_chosen(&DeviceChoice::VirtualPad, "Pad"));
    }
}
