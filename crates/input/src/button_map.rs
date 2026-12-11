//! Which console button each controller button sends. A controller button
//! is named by the console button it sends by default.

use std::collections::BTreeMap;

use crate::Button;

/// Every button, in the order the configuration file and the settings
/// list them.
pub const ALL_BUTTONS: [Button; 15] = [
    Button::A,
    Button::B,
    Button::X,
    Button::Y,
    Button::LeftShoulder,
    Button::RightShoulder,
    Button::View,
    Button::Menu,
    Button::Nexus,
    Button::LeftThumb,
    Button::RightThumb,
    Button::DPadUp,
    Button::DPadDown,
    Button::DPadLeft,
    Button::DPadRight,
];

impl Button {
    /// The button's name in the configuration file.
    pub fn name(self) -> &'static str {
        match self {
            Self::A => "a",
            Self::B => "b",
            Self::X => "x",
            Self::Y => "y",
            Self::LeftShoulder => "left_shoulder",
            Self::RightShoulder => "right_shoulder",
            Self::View => "view",
            Self::Menu => "menu",
            Self::Nexus => "guide",
            Self::LeftThumb => "left_thumb",
            Self::RightThumb => "right_thumb",
            Self::DPadUp => "dpad_up",
            Self::DPadDown => "dpad_down",
            Self::DPadLeft => "dpad_left",
            Self::DPadRight => "dpad_right",
        }
    }

    /// The button named `name` in the configuration file.
    pub fn named(name: &str) -> Option<Self> {
        ALL_BUTTONS.into_iter().find(|button| button.name() == name)
    }

    fn place(self) -> usize {
        ALL_BUTTONS
            .iter()
            .position(|&button| button == self)
            .unwrap_or_default()
    }
}

/// What each controller button sends: a console button, or nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ButtonMap([Option<Button>; 15]);

impl Default for ButtonMap {
    /// Each controller button sends its own.
    fn default() -> Self {
        Self(ALL_BUTTONS.map(Some))
    }
}

impl ButtonMap {
    /// What the controller button `from` sends.
    pub fn sends(&self, from: Button) -> Option<Button> {
        self.0[from.place()]
    }

    /// Sets the controller button `from` to send `to`, or nothing.
    pub fn set(&mut self, from: Button, to: Option<Button>) {
        self.0[from.place()] = to;
    }

    /// The controller buttons that send `to`, in their order.
    pub fn senders(&self, to: Button) -> Vec<Button> {
        ALL_BUTTONS
            .into_iter()
            .filter(|&from| self.sends(from) == Some(to))
            .collect()
    }

    /// Whether every controller button sends its own.
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// The controller buttons that do not send their own, with what they
    /// send, in their order.
    pub fn changes(&self) -> Vec<(Button, Option<Button>)> {
        ALL_BUTTONS
            .into_iter()
            .filter(|&from| self.sends(from) != Some(from))
            .map(|from| (from, self.sends(from)))
            .collect()
    }
}

/// The mappings of the controllers that have one, by controller name.
pub type ButtonMaps = BTreeMap<String, ButtonMap>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_name_gives_its_button() {
        for button in ALL_BUTTONS {
            assert_eq!(Button::named(button.name()), Some(button));
        }
        assert_eq!(Button::named("none"), None);
        assert_eq!(Button::named("A"), None);
    }

    #[test]
    fn a_map_sends_its_own_until_set() {
        let mut map = ButtonMap::default();
        assert!(map.is_default());
        assert_eq!(map.changes(), []);

        map.set(Button::X, Some(Button::Y));
        map.set(Button::Y, Some(Button::Y));
        map.set(Button::B, None);

        assert_eq!(map.sends(Button::X), Some(Button::Y));
        assert_eq!(map.senders(Button::Y), [Button::X, Button::Y]);
        assert_eq!(map.senders(Button::X), []);
        assert_eq!(
            map.changes(),
            [(Button::B, None), (Button::X, Some(Button::Y))]
        );
        assert!(!map.is_default());
    }
}
