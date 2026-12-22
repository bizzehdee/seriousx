//! Gamepad state, keyboard and mouse input, input packets and rumble.

mod button_map;
mod gamepad_state;
mod gamepads;
mod input_packet;
mod keyboard_mouse;
mod native;
mod rumble;
mod virtual_pad;

pub use button_map::{ALL_BUTTONS, ButtonMap, ButtonMaps};
pub use gamepad_state::{Button, GamepadState};
pub use gamepads::{DeviceChoice, GamepadChange, GamepadError};
pub use input_packet::InputPacketWriter;
pub use keyboard_mouse::{KeyChange, KeyState, KeyboardMouseInput, MouseChange};
pub use native::{Gamepads, controller_names};
pub use rumble::{Motor, Rumble};
/// The A button's presses, watched outside both input systems, for
/// measuring the input delay (T151).
pub use seriousx_controllers_native::{
    Battery, BatteryLevel, NativeError, PressWatch, RumbleReach,
};
pub use virtual_pad::{
    ALL_MOUSE_BUTTONS, ALL_TARGETS, Direction, MOUSE_TICK, MOUSE_WINDOW, MouseButton, PadEvent,
    PadInput, PadMap, PadTarget, Stick, VirtualPad, WindowInput,
};
