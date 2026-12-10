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

/// The virtual-key code of either Ctrl key.
const VK_CONTROL: u8 = 0x11;
/// The virtual-key code of either Alt key.
const VK_MENU: u8 = 0x12;

/// What one key event gives: the changes to send, and whether the pointer
/// is to be let go.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct KeyOutcome {
    pub send: Vec<KeyChange>,
    pub let_go: bool,
}

/// The keys sent to the console as pressed. It drops repeated presses and
/// releases of keys never sent, and turns Ctrl with Alt into letting the
/// pointer go, which the console never sees.
#[derive(Debug, Default)]
pub struct KeyState {
    held: BTreeSet<u8>,
}

impl KeyState {
    /// The outcome of the key `code` pressed or released.
    pub fn key(&mut self, code: u8, pressed: bool) -> KeyOutcome {
        if !pressed {
            let send = if self.held.remove(&code) {
                vec![KeyChange {
                    code,
                    pressed: false,
                }]
            } else {
                Vec::new()
            };
            return KeyOutcome {
                send,
                let_go: false,
            };
        }
        if self.completes_let_go(code) {
            return KeyOutcome {
                send: self.release_all(),
                let_go: true,
            };
        }
        let send = if self.held.insert(code) {
            vec![KeyChange {
                code,
                pressed: true,
            }]
        } else {
            Vec::new()
        };
        KeyOutcome {
            send,
            let_go: false,
        }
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

    fn completes_let_go(&self, code: u8) -> bool {
        match code {
            VK_CONTROL => self.held.contains(&VK_MENU),
            VK_MENU => self.held.contains(&VK_CONTROL),
            _ => false,
        }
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

        assert_eq!(keys.key(0x41, true).send, [press(0x41)]);
        assert_eq!(keys.key(0x41, false).send, [release(0x41)]);
    }

    #[test]
    fn a_repeated_press_and_a_release_never_pressed_are_not_sent() {
        let mut keys = KeyState::default();
        keys.key(0x41, true);

        assert_eq!(keys.key(0x41, true), KeyOutcome::default());
        assert_eq!(keys.key(0x42, false), KeyOutcome::default());
    }

    #[test]
    fn alt_after_ctrl_lets_go_and_releases_what_was_sent() {
        let mut keys = KeyState::default();
        keys.key(0x41, true);
        keys.key(VK_CONTROL, true);

        let outcome = keys.key(VK_MENU, true);

        assert!(outcome.let_go);
        assert_eq!(outcome.send, [release(0x11), release(0x41)]);
        assert_eq!(keys.key(VK_MENU, false), KeyOutcome::default());
        assert_eq!(keys.key(VK_CONTROL, false), KeyOutcome::default());
    }

    #[test]
    fn ctrl_after_alt_lets_go_too() {
        let mut keys = KeyState::default();
        keys.key(VK_MENU, true);

        let outcome = keys.key(VK_CONTROL, true);

        assert!(outcome.let_go);
        assert_eq!(outcome.send, [release(VK_MENU)]);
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
