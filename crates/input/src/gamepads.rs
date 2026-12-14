//! What reading the controllers gives: the changes of the followed
//! controller, the choice of which one to follow, and the dead zone and
//! trigger rest that shape a reading.

use crate::GamepadState;

/// A stick axis nearer the middle than this counts as the middle, as in the
/// reference, so that a worn stick does not drift.
const DEAD_ZONE: f32 = 0.2;

/// A trigger amount below this reads as released: a released trigger can
/// read a step above nothing, such as 1/256 on the Linux `xpad` driver's
/// range of 0 to 255.
pub(crate) const TRIGGER_REST: f32 = 0.01;

/// The controllers could not be read.
#[derive(Debug, thiserror::Error)]
#[error("the gamepads could not be read: {0}")]
pub struct GamepadError(pub(crate) String);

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
    /// The keyboard and the mouse of the window as a gamepad (#202). No
    /// controller is followed.
    VirtualPad,
}

impl DeviceChoice {
    /// The value of the input device setting that chooses keyboard and mouse.
    pub const KEYBOARD_MOUSE_NAME: &'static str = "keyboard and mouse";
    /// The value of the input device setting that chooses the virtual pad.
    pub const VIRTUAL_PAD_NAME: &'static str = "virtual pad";
}

/// Zero inside the dead zone, and the rest rescaled to the full range.
pub(crate) fn dead_zone(value: f32) -> f32 {
    if value.abs() < DEAD_ZONE {
        return 0.0;
    }
    (value - value.signum() * DEAD_ZONE) / (1.0 - DEAD_ZONE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dead_zone_holds_the_middle_and_the_rest_is_rescaled() {
        assert_eq!(dead_zone(0.19), 0.0);
        assert_eq!(dead_zone(-1.0), -1.0);
        assert!((dead_zone(0.6) - 0.5).abs() < 1e-6);
        assert_eq!(dead_zone(-0.2), 0.0);
    }
}
