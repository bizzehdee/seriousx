//! The Windows virtual-key code of each key that is sent to the console.
//!
//! The codes are from Microsoft's table, archived in
//! `research/sources/ms-learn-virtual-key-codes-2026-12-10.md`. Left and right
//! Shift, Ctrl and Alt give the one code each that a browser's `keyCode`
//! gives, as the reference sends it. Punctuation keys are named by their
//! place on a US keyboard, as the table does. F3 and F11, the client's
//! keys by default, have no code here, so they are never sent.

use winit::keyboard::KeyCode;

/// Each key sent, with its virtual-key code.
const KEYS: &[(KeyCode, u8)] = &[
    (KeyCode::KeyA, 0x41),
    (KeyCode::KeyB, 0x42),
    (KeyCode::KeyC, 0x43),
    (KeyCode::KeyD, 0x44),
    (KeyCode::KeyE, 0x45),
    (KeyCode::KeyF, 0x46),
    (KeyCode::KeyG, 0x47),
    (KeyCode::KeyH, 0x48),
    (KeyCode::KeyI, 0x49),
    (KeyCode::KeyJ, 0x4A),
    (KeyCode::KeyK, 0x4B),
    (KeyCode::KeyL, 0x4C),
    (KeyCode::KeyM, 0x4D),
    (KeyCode::KeyN, 0x4E),
    (KeyCode::KeyO, 0x4F),
    (KeyCode::KeyP, 0x50),
    (KeyCode::KeyQ, 0x51),
    (KeyCode::KeyR, 0x52),
    (KeyCode::KeyS, 0x53),
    (KeyCode::KeyT, 0x54),
    (KeyCode::KeyU, 0x55),
    (KeyCode::KeyV, 0x56),
    (KeyCode::KeyW, 0x57),
    (KeyCode::KeyX, 0x58),
    (KeyCode::KeyY, 0x59),
    (KeyCode::KeyZ, 0x5A),
    (KeyCode::Digit0, 0x30),
    (KeyCode::Digit1, 0x31),
    (KeyCode::Digit2, 0x32),
    (KeyCode::Digit3, 0x33),
    (KeyCode::Digit4, 0x34),
    (KeyCode::Digit5, 0x35),
    (KeyCode::Digit6, 0x36),
    (KeyCode::Digit7, 0x37),
    (KeyCode::Digit8, 0x38),
    (KeyCode::Digit9, 0x39),
    (KeyCode::F1, 0x70),
    (KeyCode::F2, 0x71),
    (KeyCode::F4, 0x73),
    (KeyCode::F5, 0x74),
    (KeyCode::F6, 0x75),
    (KeyCode::F7, 0x76),
    (KeyCode::F8, 0x77),
    (KeyCode::F9, 0x78),
    (KeyCode::F10, 0x79),
    (KeyCode::F12, 0x7B),
    (KeyCode::F13, 0x7C),
    (KeyCode::F14, 0x7D),
    (KeyCode::F15, 0x7E),
    (KeyCode::F16, 0x7F),
    (KeyCode::F17, 0x80),
    (KeyCode::F18, 0x81),
    (KeyCode::F19, 0x82),
    (KeyCode::F20, 0x83),
    (KeyCode::F21, 0x84),
    (KeyCode::F22, 0x85),
    (KeyCode::F23, 0x86),
    (KeyCode::F24, 0x87),
    (KeyCode::Numpad0, 0x60),
    (KeyCode::Numpad1, 0x61),
    (KeyCode::Numpad2, 0x62),
    (KeyCode::Numpad3, 0x63),
    (KeyCode::Numpad4, 0x64),
    (KeyCode::Numpad5, 0x65),
    (KeyCode::Numpad6, 0x66),
    (KeyCode::Numpad7, 0x67),
    (KeyCode::Numpad8, 0x68),
    (KeyCode::Numpad9, 0x69),
    (KeyCode::NumpadMultiply, 0x6A),
    (KeyCode::NumpadAdd, 0x6B),
    (KeyCode::NumpadSubtract, 0x6D),
    (KeyCode::NumpadDecimal, 0x6E),
    (KeyCode::NumpadDivide, 0x6F),
    (KeyCode::NumpadEnter, 0x0D),
    (KeyCode::Backspace, 0x08),
    (KeyCode::Tab, 0x09),
    (KeyCode::Enter, 0x0D),
    (KeyCode::ShiftLeft, 0x10),
    (KeyCode::ShiftRight, 0x10),
    (KeyCode::ControlLeft, 0x11),
    (KeyCode::ControlRight, 0x11),
    (KeyCode::AltLeft, 0x12),
    (KeyCode::AltRight, 0x12),
    (KeyCode::Pause, 0x13),
    (KeyCode::CapsLock, 0x14),
    (KeyCode::Escape, 0x1B),
    (KeyCode::Space, 0x20),
    (KeyCode::PageUp, 0x21),
    (KeyCode::PageDown, 0x22),
    (KeyCode::End, 0x23),
    (KeyCode::Home, 0x24),
    (KeyCode::ArrowLeft, 0x25),
    (KeyCode::ArrowUp, 0x26),
    (KeyCode::ArrowRight, 0x27),
    (KeyCode::ArrowDown, 0x28),
    (KeyCode::PrintScreen, 0x2C),
    (KeyCode::Insert, 0x2D),
    (KeyCode::Delete, 0x2E),
    (KeyCode::SuperLeft, 0x5B),
    (KeyCode::SuperRight, 0x5C),
    (KeyCode::ContextMenu, 0x5D),
    (KeyCode::NumLock, 0x90),
    (KeyCode::ScrollLock, 0x91),
    (KeyCode::Semicolon, 0xBA),
    (KeyCode::Equal, 0xBB),
    (KeyCode::Comma, 0xBC),
    (KeyCode::Minus, 0xBD),
    (KeyCode::Period, 0xBE),
    (KeyCode::Slash, 0xBF),
    (KeyCode::Backquote, 0xC0),
    (KeyCode::BracketLeft, 0xDB),
    (KeyCode::Backslash, 0xDC),
    (KeyCode::BracketRight, 0xDD),
    (KeyCode::Quote, 0xDE),
    (KeyCode::IntlBackslash, 0xE2),
];

/// The virtual-key code of `key`, or none when the key is not sent.
pub(crate) fn virtual_key(key: KeyCode) -> Option<u8> {
    KEYS.iter()
        .find(|(mapped, _)| *mapped == key)
        .map(|&(_, code)| code)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    /// The archived excerpt of Microsoft's table.
    const TABLE: &str =
        include_str!("../../../research/sources/ms-learn-virtual-key-codes-2026-12-10.md");

    /// Every code that a row of the excerpt gives, single or as a range.
    fn codes_in_the_table() -> BTreeSet<u8> {
        let hex = |text: &str| u8::from_str_radix(text.trim().trim_start_matches("0x"), 16).ok();
        TABLE
            .lines()
            .filter_map(|line| line.split('|').nth(2))
            .flat_map(|value| match value.split_once(" to ") {
                Some((first, last)) => match (hex(first), hex(last)) {
                    (Some(first), Some(last)) => (first..=last).collect(),
                    _ => Vec::new(),
                },
                None => hex(value).into_iter().collect(),
            })
            .collect()
    }

    #[test]
    fn every_code_is_in_microsofts_table() {
        let table = codes_in_the_table();

        for (key, code) in KEYS {
            assert!(table.contains(code), "{key:?} gives 0x{code:02X}");
        }
    }

    #[test]
    fn each_key_appears_once() {
        let keys: BTreeSet<String> = KEYS.iter().map(|(key, _)| format!("{key:?}")).collect();

        assert_eq!(keys.len(), KEYS.len());
    }

    #[test]
    fn the_clients_own_keys_are_not_sent() {
        assert_eq!(virtual_key(KeyCode::F3), None);
        assert_eq!(virtual_key(KeyCode::F11), None);
    }

    #[test]
    fn letters_digits_and_navigation_keys_have_their_codes() {
        assert_eq!(virtual_key(KeyCode::KeyA), Some(0x41));
        assert_eq!(virtual_key(KeyCode::Digit7), Some(0x37));
        assert_eq!(virtual_key(KeyCode::Enter), Some(0x0D));
        assert_eq!(virtual_key(KeyCode::Escape), Some(0x1B));
        assert_eq!(virtual_key(KeyCode::ArrowDown), Some(0x28));
        assert_eq!(virtual_key(KeyCode::ControlRight), Some(0x11));
        assert_eq!(virtual_key(KeyCode::F12), Some(0x7B));
    }
}
