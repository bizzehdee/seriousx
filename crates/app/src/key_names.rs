//! The names of keys as the settings show them, in the language shown, from
//! their W3C `code` names, which `seriousx.toml` holds.

use crate::text;

/// The name of the key `code`, such as `ArrowUp`, in a client key's binding.
pub(crate) fn full(code: &str) -> String {
    match parts(code) {
        Parts::Letter(letter) => text::key_letter(letter),
        Parts::Digit(digit) => text::key_digit(digit),
        Parts::Numpad(key) => text::key_numpad(named(key).unwrap_or(key)),
        Parts::Whole => named(code).unwrap_or(code).to_owned(),
    }
}

/// The name of the key `code` on the virtual pad's outline, which has less
/// room: `KeyW` as W, `ArrowUp` as Up, `ShiftLeft` as LShift.
pub(crate) fn short(code: &str) -> String {
    match parts(code) {
        Parts::Letter(key) | Parts::Digit(key) => key.to_owned(),
        Parts::Numpad(key) => text::key_numpad_short(named(key).unwrap_or(key)),
        Parts::Whole => match code {
            "ArrowUp" => text::key_arrow_up_short().to_owned(),
            "ArrowDown" => text::key_arrow_down_short().to_owned(),
            "ArrowLeft" => text::key_arrow_left_short().to_owned(),
            "ArrowRight" => text::key_arrow_right_short().to_owned(),
            "ShiftLeft" => text::key_left_modifier(text::key_shift()),
            "ShiftRight" => text::key_right_modifier(text::key_shift()),
            "ControlLeft" => text::key_left_modifier(text::key_ctrl()),
            "ControlRight" => text::key_right_modifier(text::key_ctrl()),
            "AltLeft" => text::key_left_modifier(text::key_alt()),
            "AltRight" => text::key_right_modifier(text::key_alt()),
            _ => named(code).unwrap_or(code).to_owned(),
        },
    }
}

enum Parts<'a> {
    Letter(&'a str),
    Digit(&'a str),
    /// A key of the number pad, by the rest of its name.
    Numpad(&'a str),
    Whole,
}

fn parts(code: &str) -> Parts<'_> {
    if let Some(letter) = code.strip_prefix("Key") {
        Parts::Letter(letter)
    } else if let Some(digit) = code.strip_prefix("Digit") {
        Parts::Digit(digit)
    } else if let Some(key) = code.strip_prefix("Numpad") {
        Parts::Numpad(key)
    } else {
        Parts::Whole
    }
}

/// The name of a key that has a word for a name; none for the others, such
/// as F1.
fn named(code: &str) -> Option<&'static str> {
    Some(match code {
        "Add" => text::key_add(),
        "ArrowDown" => text::key_arrow_down(),
        "ArrowLeft" => text::key_arrow_left(),
        "ArrowRight" => text::key_arrow_right(),
        "ArrowUp" => text::key_arrow_up(),
        "Backquote" => text::key_backquote(),
        "Backslash" => text::key_backslash(),
        "Backspace" => text::key_backspace(),
        "BracketLeft" => text::key_bracket_left(),
        "BracketRight" => text::key_bracket_right(),
        "CapsLock" => text::key_caps_lock(),
        "Comma" => text::key_comma(),
        "ContextMenu" => text::key_context_menu(),
        "Decimal" => text::key_decimal(),
        "Delete" => text::key_delete(),
        "Divide" => text::key_divide(),
        "End" => text::key_end(),
        "Enter" => text::key_enter(),
        "Equal" => text::key_equal(),
        "Escape" => text::key_escape(),
        "Home" => text::key_home(),
        "Insert" => text::key_insert(),
        "IntlBackslash" => text::key_intl_backslash(),
        "Minus" => text::key_minus(),
        "Multiply" => text::key_multiply(),
        "NumLock" => text::key_num_lock(),
        "PageDown" => text::key_page_down(),
        "PageUp" => text::key_page_up(),
        "Pause" => text::key_pause(),
        "Period" => text::key_period(),
        "PrintScreen" => text::key_print_screen(),
        "Quote" => text::key_quote(),
        "ScrollLock" => text::key_scroll_lock(),
        "Semicolon" => text::key_semicolon(),
        "Slash" => text::key_slash(),
        "Space" => text::key_space(),
        "Subtract" => text::key_subtract(),
        "Tab" => text::key_tab(),
        _ => return None,
    })
}
