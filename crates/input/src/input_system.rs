//! The choice of controller input system (T146): "Compatible", through
//! `gilrs`, the default, or "Native", the project's own backend.

use std::time::Duration;

use crate::{
    Button, ButtonMaps, DeviceChoice, GamepadChange, GamepadError, GamepadState, Rumble,
    gamepads::{GilrsGamepads, gilrs_controller_names},
    native::{self, NativeGamepads},
};

/// Which system reads the controllers.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum InputSystem {
    /// `gilrs`.
    #[default]
    Compatible,
    /// The project's own backend, on each system's interfaces.
    Native,
}

/// Reads the controllers through the chosen system and follows the one that
/// a [`DeviceChoice`] names.
pub struct Gamepads(Inner);

enum Inner {
    Compatible(GilrsGamepads),
    Native(NativeGamepads),
}

impl Gamepads {
    /// Follows the controller that `choice` names, with its mapping in
    /// `maps`, read through `system`.
    pub fn new(
        choice: DeviceChoice,
        maps: ButtonMaps,
        system: InputSystem,
    ) -> Result<Self, GamepadError> {
        Ok(match system {
            InputSystem::Compatible => Self(Inner::Compatible(GilrsGamepads::new(choice, maps)?)),
            InputSystem::Native => Self(Inner::Native(NativeGamepads::new(choice, maps)?)),
        })
    }

    /// Whether a gamepad is followed now.
    pub fn is_connected(&self) -> bool {
        match &self.0 {
            Inner::Compatible(gamepads) => gamepads.is_connected(),
            Inner::Native(gamepads) => gamepads.is_connected(),
        }
    }

    /// The followed gamepad's state now.
    pub fn state(&self) -> Option<GamepadState> {
        match &self.0 {
            Inner::Compatible(gamepads) => gamepads.state(),
            Inner::Native(gamepads) => gamepads.state(),
        }
    }

    /// Plays `rumble` on the followed gamepad, in place of the one playing.
    pub fn rumble(&mut self, rumble: &Rumble) {
        match &mut self.0 {
            Inner::Compatible(gamepads) => gamepads.rumble(rumble),
            Inner::Native(gamepads) => gamepads.rumble(rumble),
        }
    }

    /// Waits up to `timeout` for an event, and gives what it changed for
    /// the followed gamepad.
    pub fn next_change(&mut self, timeout: Option<Duration>) -> Option<GamepadChange> {
        match &mut self.0 {
            Inner::Compatible(gamepads) => gamepads.next_change(timeout),
            Inner::Native(gamepads) => gamepads.next_change(timeout),
        }
    }

    /// Waits up to `timeout` for an event, and gives the controller button
    /// that it pressed on the followed controller, before any mapping.
    pub fn next_press(&mut self, timeout: Option<Duration>) -> Option<Button> {
        match &mut self.0 {
            Inner::Compatible(gamepads) => gamepads.next_press(timeout),
            Inner::Native(gamepads) => gamepads.next_press(timeout),
        }
    }
}

/// The names of the connected controllers, as `system` reports them: the
/// names that [`DeviceChoice::Named`] takes.
pub fn controller_names(system: InputSystem) -> Result<Vec<String>, GamepadError> {
    match system {
        InputSystem::Compatible => gilrs_controller_names(),
        InputSystem::Native => native::names(),
    }
}
