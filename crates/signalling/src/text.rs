//! Checks on text that the streaming service sends.

/// Whether `value` is an identifier: 1 to `max_bytes` printable ASCII
/// characters without a space.
pub(crate) fn is_identifier(value: &str, max_bytes: usize) -> bool {
    (1..=max_bytes).contains(&value.len()) && value.bytes().all(|byte| byte.is_ascii_graphic())
}

/// Whether `value` can be shown to the user: 1 to `max_bytes` bytes and no
/// control character. A control character could change what a terminal
/// shows.
pub(crate) fn is_display_text(value: &str, max_bytes: usize) -> bool {
    (1..=max_bytes).contains(&value.len()) && !value.chars().any(char::is_control)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_identifier_is_printable_ascii_without_a_space() {
        assert!(is_identifier("F000000000000000", 64));
        assert!(is_identifier("Connected-Standby_1", 64));

        for value in ["", "two words", "tab\there", "caf\u{e9}", "line\nbreak"] {
            assert!(!is_identifier(value, 64), "{value:?}");
        }
        assert!(!is_identifier("abcde", 4));
    }

    #[test]
    fn display_text_has_no_control_character() {
        assert!(is_display_text("Living room Xbox", 64));
        assert!(is_display_text("Salle \u{e0} manger", 64));

        for value in ["", "red\u{1b}[31m", "line\nbreak", "bell\u{7}", "c1\u{9b}"] {
            assert!(!is_display_text(value, 64), "{value:?}");
        }
        assert!(!is_display_text("abcde", 4));
    }
}
