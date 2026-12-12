//! Gamepad state, keyboard and mouse input, input packets and rumble.

mod button_map;
mod gamepad_state;
mod gamepads;
mod input_packet;
mod input_system;
mod keyboard_mouse;
mod native;
mod rumble;

pub use button_map::{ALL_BUTTONS, ButtonMap, ButtonMaps};
pub use gamepad_state::{Button, GamepadState};
pub use gamepads::{DeviceChoice, GamepadChange, GamepadError};
pub use input_packet::InputPacketWriter;
pub use input_system::{Gamepads, InputSystem, controller_names};
pub use keyboard_mouse::{KeyChange, KeyState, KeyboardMouseInput, MouseChange};
pub use rumble::Rumble;
/// The A button's presses, watched outside both input systems, for
/// measuring the input delay (T151).
pub use seriousx_controllers_native::{NativeError, PressWatch};
