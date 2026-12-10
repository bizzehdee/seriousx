//! Keyboard and mouse input as the console takes it: Windows virtual-key
//! codes and relative mouse movement (see `docs/decisions/m6-keyboard-mouse.md`).

use std::collections::BTreeSet;

/// A key pressed or released, by its Windows virtual-key code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyChange {
    pub code: u8,
    pub pressed: bool,
}

/// A movement of the mouse, and the buttons held: 1 left, 2 right, 4 middle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MouseChange {
    pub dx: i32,
    pub dy: i32,
    pub buttons: u8,
}

/// A change of the keyboard or the mouse, on its way to the console.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyboardMouseInput {
    Key(KeyChange),
    Mouse(MouseChange),
}

/// The keys sent to the console as pressed. It drops repeated presses and
/// releases of keys never sent.
#[derive(Debug, Default)]
pub struct KeyState {
    held: BTreeSet<u8>,
}

impl KeyState {
    /// What to send for the key `code` pressed or released: nothing for a
    /// repeated press or for the release of a key never sent.
    pub fn key(&mut self, code: u8, pressed: bool) -> Option<KeyChange> {
        let changed = if pressed {
            self.held.insert(code)
        } else {
            self.held.remove(&code)
        };
        changed.then_some(KeyChange { code, pressed })
    }

    /// A release of every key held, which empties the state.
    pub fn release_all(&mut self) -> Vec<KeyChange> {
        std::mem::take(&mut self.held)
            .into_iter()
            .map(|code| KeyChange {
                code,
                pressed: false,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(code: u8) -> KeyChange {
        KeyChange {
            code,
            pressed: true,
        }
    }

    fn release(code: u8) -> KeyChange {
        KeyChange {
            code,
            pressed: false,
        }
    }

    #[test]
    fn a_press_and_its_release_are_sent() {
        let mut keys = KeyState::default();

        assert_eq!(keys.key(0x41, true), Some(press(0x41)));
        assert_eq!(keys.key(0x41, false), Some(release(0x41)));
    }

    #[test]
    fn a_repeated_press_and_a_release_never_pressed_are_not_sent() {
        let mut keys = KeyState::default();
        keys.key(0x41, true);

        assert_eq!(keys.key(0x41, true), None);
        assert_eq!(keys.key(0x42, false), None);
    }

    #[test]
    fn ctrl_and_alt_are_sent_as_any_other_keys() {
        let mut keys = KeyState::default();

        assert_eq!(keys.key(0x11, true), Some(press(0x11)));
        assert_eq!(keys.key(0x12, true), Some(press(0x12)));
        assert_eq!(keys.key(0x12, false), Some(release(0x12)));
    }

    #[test]
    fn release_all_releases_every_held_key_once() {
        let mut keys = KeyState::default();
        keys.key(0x41, true);
        keys.key(0x26, true);

        assert_eq!(keys.release_all(), [release(0x26), release(0x41)]);
        assert_eq!(keys.release_all(), []);
    }
}
