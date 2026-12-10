//! The window's keyboard and mouse, sent to the session when the input
//! device setting chooses them (see `docs/decisions/m6-keyboard-mouse.md`).
//!
//! A click holds the pointer in the window and hides it; while it is held,
//! the mouse's movement and buttons are sent. Ctrl and Alt pressed together
//! let it go. Keys are sent while the window has focus, held or not.

use seriousx_input::{KeyChange, KeyState, KeyboardMouseInput, MouseChange};
use tokio::sync::mpsc::UnboundedSender;
use winit::{
    event::{ElementState, MouseButton},
    keyboard::PhysicalKey,
    window::{CursorGrabMode, Window},
};

use crate::virtual_keys::virtual_key;

/// The reference sends twice the pointer's movement.
const MOVEMENT_SCALE: f64 = 2.0;

/// The bits of the mouse's buttons in a mouse frame.
const LEFT: u8 = 1;
const RIGHT: u8 = 2;
const MIDDLE: u8 = 4;

/// Holds the pointer in the window and lets it go.
pub(crate) trait Pointer {
    /// Holds the pointer and hides it. False when the system refuses.
    fn hold(&self) -> bool;
    /// Lets the pointer go and shows it.
    fn let_go(&self);
}

impl Pointer for Window {
    fn hold(&self) -> bool {
        // Locked is not offered on Windows or X11; Confined is.
        let held = self
            .set_cursor_grab(CursorGrabMode::Locked)
            .or_else(|_| self.set_cursor_grab(CursorGrabMode::Confined));
        match held {
            Ok(()) => {
                self.set_cursor_visible(false);
                true
            }
            Err(error) => {
                tracing::warn!(%error, "the pointer could not be held in the window");
                false
            }
        }
    }

    fn let_go(&self) {
        if let Err(error) = self.set_cursor_grab(CursorGrabMode::None) {
            tracing::warn!(%error, "the pointer could not be let go");
        }
        self.set_cursor_visible(true);
    }
}

/// The keyboard and mouse state of the window, and the way to the session.
pub(crate) struct WindowKeyboardMouse {
    to_session: UnboundedSender<KeyboardMouseInput>,
    keys: KeyState,
    buttons: u8,
    held: bool,
}

impl WindowKeyboardMouse {
    pub(crate) fn new(to_session: UnboundedSender<KeyboardMouseInput>) -> Self {
        Self {
            to_session,
            keys: KeyState::default(),
            buttons: 0,
            held: false,
        }
    }

    /// Whether the pointer is held for the console.
    pub(crate) fn is_held(&self) -> bool {
        self.held
    }

    /// A key pressed or released in the window. A key without a virtual-key
    /// code, F3 and F11 among them, is not sent.
    pub(crate) fn key(&mut self, pointer: &impl Pointer, key: PhysicalKey, state: ElementState) {
        let PhysicalKey::Code(key) = key else {
            return;
        };
        let Some(code) = virtual_key(key) else {
            return;
        };
        let outcome = self.keys.key(code, state == ElementState::Pressed);
        self.send_keys(outcome.send);
        if outcome.let_go {
            self.let_go(pointer);
        }
    }

    /// A button of the mouse pressed or released in the window. While the
    /// pointer is not held, a press holds it and is not sent.
    pub(crate) fn button(
        &mut self,
        pointer: &impl Pointer,
        button: MouseButton,
        state: ElementState,
    ) {
        if !self.held {
            if state == ElementState::Pressed {
                self.held = pointer.hold();
            }
            return;
        }
        let bit = match button {
            MouseButton::Left => LEFT,
            MouseButton::Right => RIGHT,
            MouseButton::Middle => MIDDLE,
            _ => return,
        };
        let buttons = match state {
            ElementState::Pressed => self.buttons | bit,
            ElementState::Released => self.buttons & !bit,
        };
        if buttons != self.buttons {
            self.buttons = buttons;
            self.send_mouse(0, 0);
        }
    }

    /// The mouse's movement, from the device. Sent only while the pointer
    /// is held.
    pub(crate) fn motion(&mut self, (dx, dy): (f64, f64)) {
        if !self.held {
            return;
        }
        // `as` saturates a value past the range of i32.
        let (dx, dy) = (
            (dx * MOVEMENT_SCALE).round() as i32,
            (dy * MOVEMENT_SCALE).round() as i32,
        );
        if (dx, dy) != (0, 0) {
            self.send_mouse(dx, dy);
        }
    }

    /// The window lost focus: every key and button is released, and the
    /// pointer let go.
    pub(crate) fn focus_lost(&mut self, pointer: &impl Pointer) {
        let released = self.keys.release_all();
        self.send_keys(released);
        self.let_go(pointer);
    }

    fn let_go(&mut self, pointer: &impl Pointer) {
        if self.buttons != 0 {
            self.buttons = 0;
            self.send_mouse(0, 0);
        }
        if self.held {
            pointer.let_go();
            self.held = false;
        }
    }

    fn send_keys(&self, keys: Vec<KeyChange>) {
        for key in keys {
            self.send(KeyboardMouseInput::Key(key));
        }
    }

    fn send_mouse(&self, dx: i32, dy: i32) {
        self.send(KeyboardMouseInput::Mouse(MouseChange {
            dx,
            dy,
            buttons: self.buttons,
        }));
    }

    fn send(&self, input: KeyboardMouseInput) {
        // The session has ended when its end is gone; the window closes soon.
        let _ = self.to_session.send(input);
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};
    use winit::keyboard::KeyCode;

    use super::*;

    /// A pointer that counts what it was told, and refuses to be held
    /// when `refuses` is set.
    #[derive(Default)]
    struct FakePointer {
        refuses: bool,
        holds: Cell<u32>,
        let_gos: Cell<u32>,
    }

    impl Pointer for FakePointer {
        fn hold(&self) -> bool {
            self.holds.set(self.holds.get() + 1);
            !self.refuses
        }

        fn let_go(&self) {
            self.let_gos.set(self.let_gos.get() + 1);
        }
    }

    fn window() -> (WindowKeyboardMouse, UnboundedReceiver<KeyboardMouseInput>) {
        let (sender, receiver) = unbounded_channel();
        (WindowKeyboardMouse::new(sender), receiver)
    }

    fn sent(receiver: &mut UnboundedReceiver<KeyboardMouseInput>) -> Vec<KeyboardMouseInput> {
        std::iter::from_fn(|| receiver.try_recv().ok()).collect()
    }

    fn key(code: u8, pressed: bool) -> KeyboardMouseInput {
        KeyboardMouseInput::Key(KeyChange { code, pressed })
    }

    fn mouse(dx: i32, dy: i32, buttons: u8) -> KeyboardMouseInput {
        KeyboardMouseInput::Mouse(MouseChange { dx, dy, buttons })
    }

    #[test]
    fn keys_are_sent_by_their_code_and_the_clients_keys_are_not() {
        let (mut window, mut receiver) = window();
        let pointer = FakePointer::default();

        window.key(
            &pointer,
            PhysicalKey::Code(KeyCode::KeyA),
            ElementState::Pressed,
        );
        window.key(
            &pointer,
            PhysicalKey::Code(KeyCode::F3),
            ElementState::Pressed,
        );
        window.key(
            &pointer,
            PhysicalKey::Code(KeyCode::KeyA),
            ElementState::Released,
        );

        assert_eq!(sent(&mut receiver), [key(0x41, true), key(0x41, false)]);
    }

    #[test]
    fn the_first_click_holds_the_pointer_and_is_not_sent() {
        let (mut window, mut receiver) = window();
        let pointer = FakePointer::default();

        window.motion((5.0, 5.0));
        window.button(&pointer, MouseButton::Left, ElementState::Pressed);
        window.button(&pointer, MouseButton::Left, ElementState::Released);

        assert_eq!(pointer.holds.get(), 1);
        assert_eq!(sent(&mut receiver), []);
    }

    #[test]
    fn while_held_the_movement_is_doubled_and_the_buttons_sent() {
        let (mut window, mut receiver) = window();
        let pointer = FakePointer::default();
        window.button(&pointer, MouseButton::Left, ElementState::Pressed);

        window.motion((3.0, -1.5));
        window.button(&pointer, MouseButton::Right, ElementState::Pressed);
        window.button(&pointer, MouseButton::Middle, ElementState::Pressed);
        window.button(&pointer, MouseButton::Right, ElementState::Released);

        assert_eq!(
            sent(&mut receiver),
            [
                mouse(6, -3, 0),
                mouse(0, 0, 2),
                mouse(0, 0, 6),
                mouse(0, 0, 4)
            ]
        );
    }

    #[test]
    fn a_refused_hold_sends_nothing_and_the_next_click_tries_again() {
        let (mut window, mut receiver) = window();
        let pointer = FakePointer {
            refuses: true,
            ..FakePointer::default()
        };

        window.button(&pointer, MouseButton::Left, ElementState::Pressed);
        window.motion((3.0, 3.0));
        window.button(&pointer, MouseButton::Left, ElementState::Pressed);

        assert_eq!(pointer.holds.get(), 2);
        assert_eq!(sent(&mut receiver), []);
    }

    #[test]
    fn ctrl_and_alt_let_go_and_release_what_was_held() {
        let (mut window, mut receiver) = window();
        let pointer = FakePointer::default();
        window.button(&pointer, MouseButton::Left, ElementState::Pressed);
        window.button(&pointer, MouseButton::Left, ElementState::Pressed);
        sent(&mut receiver);

        window.key(
            &pointer,
            PhysicalKey::Code(KeyCode::ControlLeft),
            ElementState::Pressed,
        );
        window.key(
            &pointer,
            PhysicalKey::Code(KeyCode::AltLeft),
            ElementState::Pressed,
        );
        window.motion((4.0, 4.0));

        assert_eq!(pointer.let_gos.get(), 1);
        assert_eq!(
            sent(&mut receiver),
            [key(0x11, true), key(0x11, false), mouse(0, 0, 0)]
        );
    }

    #[test]
    fn losing_focus_releases_every_key_and_button() {
        let (mut window, mut receiver) = window();
        let pointer = FakePointer::default();
        window.button(&pointer, MouseButton::Left, ElementState::Pressed);
        window.button(&pointer, MouseButton::Right, ElementState::Pressed);
        window.key(
            &pointer,
            PhysicalKey::Code(KeyCode::KeyW),
            ElementState::Pressed,
        );
        sent(&mut receiver);

        window.focus_lost(&pointer);

        assert_eq!(pointer.let_gos.get(), 1);
        assert_eq!(sent(&mut receiver), [key(0x57, false), mouse(0, 0, 0)]);
    }
}
