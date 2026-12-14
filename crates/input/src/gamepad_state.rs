/// A button of an Xbox gamepad. The value is its bit in the input
/// packet's button mask (`src/channel/input/packet.ts` of the reference).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u16)]
pub enum Button {
    Nexus = 1 << 1,
    Menu = 1 << 2,
    View = 1 << 3,
    A = 1 << 4,
    B = 1 << 5,
    X = 1 << 6,
    Y = 1 << 7,
    DPadUp = 1 << 8,
    DPadDown = 1 << 9,
    DPadLeft = 1 << 10,
    DPadRight = 1 << 11,
    LeftShoulder = 1 << 12,
    RightShoulder = 1 << 13,
    LeftThumb = 1 << 14,
    RightThumb = 1 << 15,
}

/// What a gamepad holds at one moment.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct GamepadState {
    /// The pressed buttons, as the bits of `Button`.
    pub buttons: u16,
    /// Each stick's x and y, from -1 to 1, with right and up positive.
    pub left_stick: (f32, f32),
    pub right_stick: (f32, f32),
    /// From 0 when released to 1 when fully pressed.
    pub left_trigger: f32,
    pub right_trigger: f32,
}

impl GamepadState {
    pub fn press(&mut self, button: Button, pressed: bool) {
        if pressed {
            self.buttons |= button as u16;
        } else {
            self.buttons &= !(button as u16);
        }
    }

    pub fn is_pressed(&self, button: Button) -> bool {
        self.buttons & button as u16 != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_button_is_pressed_and_released() {
        let mut state = GamepadState::default();

        state.press(Button::A, true);
        state.press(Button::Nexus, true);
        assert_eq!(state.buttons, 16 | 2);
        assert!(state.is_pressed(Button::A));

        state.press(Button::A, false);
        assert!(!state.is_pressed(Button::A));
        assert_eq!(state.buttons, 2);
    }
}
