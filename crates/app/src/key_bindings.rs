//! The client's own keys: which key or combination does each of its
//! actions, how a binding is written in the configuration file, how key
//! events become an action, and how a new binding is set by pressing it.

use std::fmt;

use winit::keyboard::KeyCode;

/// Each key that can be bound, with the name that `winit` gives it, which
/// is its W3C UI Events `code` value.
macro_rules! bindable {
    ($($key:ident),* $(,)?) => {
        const BINDABLE: &[(KeyCode, &str)] = &[$((KeyCode::$key, stringify!($key))),*];
    };
}

bindable!(
    KeyA,
    KeyB,
    KeyC,
    KeyD,
    KeyE,
    KeyF,
    KeyG,
    KeyH,
    KeyI,
    KeyJ,
    KeyK,
    KeyL,
    KeyM,
    KeyN,
    KeyO,
    KeyP,
    KeyQ,
    KeyR,
    KeyS,
    KeyT,
    KeyU,
    KeyV,
    KeyW,
    KeyX,
    KeyY,
    KeyZ,
    Digit0,
    Digit1,
    Digit2,
    Digit3,
    Digit4,
    Digit5,
    Digit6,
    Digit7,
    Digit8,
    Digit9,
    F1,
    F2,
    F3,
    F4,
    F5,
    F6,
    F7,
    F8,
    F9,
    F10,
    F11,
    F12,
    F13,
    F14,
    F15,
    F16,
    F17,
    F18,
    F19,
    F20,
    F21,
    F22,
    F23,
    F24,
    ArrowUp,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
    Home,
    End,
    PageUp,
    PageDown,
    Insert,
    Delete,
    Backquote,
    Minus,
    Equal,
    BracketLeft,
    BracketRight,
    Backslash,
    Semicolon,
    Quote,
    Comma,
    Period,
    Slash,
    IntlBackslash,
    Numpad0,
    Numpad1,
    Numpad2,
    Numpad3,
    Numpad4,
    Numpad5,
    Numpad6,
    Numpad7,
    Numpad8,
    Numpad9,
    NumpadAdd,
    NumpadSubtract,
    NumpadMultiply,
    NumpadDivide,
    NumpadDecimal,
    NumpadEnter,
    Space,
    Tab,
    Enter,
    Backspace,
    Pause,
    PrintScreen,
    ScrollLock,
    CapsLock,
    NumLock,
    ContextMenu,
);

/// The name of `key`, when it can be bound.
fn name_of(key: KeyCode) -> Option<&'static str> {
    BINDABLE
        .iter()
        .find(|(bindable, _)| *bindable == key)
        .map(|(_, name)| *name)
}

/// The key named `name`, when it can be bound.
fn key_named(name: &str) -> Option<KeyCode> {
    BINDABLE
        .iter()
        .find(|(_, bindable)| *bindable == name)
        .map(|(key, _)| *key)
}

/// The keys the virtual pad takes besides the bindable ones (#202): Escape
/// and the modifiers, which a binding cannot be alone.
const PAD_ONLY: &[(KeyCode, &str)] = &[
    (KeyCode::Escape, "Escape"),
    (KeyCode::ShiftLeft, "ShiftLeft"),
    (KeyCode::ShiftRight, "ShiftRight"),
    (KeyCode::ControlLeft, "ControlLeft"),
    (KeyCode::ControlRight, "ControlRight"),
    (KeyCode::AltLeft, "AltLeft"),
    (KeyCode::AltRight, "AltRight"),
];

/// The name of `key`, when the virtual pad can take it.
pub(crate) fn pad_key_name(key: KeyCode) -> Option<&'static str> {
    name_of(key).or_else(|| {
        PAD_ONLY
            .iter()
            .find(|(pad, _)| *pad == key)
            .map(|(_, name)| *name)
    })
}

/// Whether the virtual pad can take the key named `name`.
pub(crate) fn is_pad_key(name: &str) -> bool {
    key_named(name).is_some() || PAD_ONLY.iter().any(|(_, pad)| *pad == name)
}

/// The modifiers of a binding, or those held; left and right are the same.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Modifiers {
    pub(crate) ctrl: bool,
    pub(crate) alt: bool,
    pub(crate) shift: bool,
}

impl Modifiers {
    fn any(self) -> bool {
        self.ctrl || self.alt || self.shift
    }

    fn union(self, other: Self) -> Self {
        Self {
            ctrl: self.ctrl || other.ctrl,
            alt: self.alt || other.alt,
            shift: self.shift || other.shift,
        }
    }
}

/// A key or combination that does an action: modifiers with one key, or
/// at least one modifier alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(try_from = "String")]
pub(crate) struct Binding {
    modifiers: Modifiers,
    key: Option<KeyCode>,
}

impl Binding {
    /// No key and no modifier, which no press matches: the mute's while the
    /// key fallbacks before it run (#215).
    pub(crate) const NONE: Self = Self {
        modifiers: Modifiers {
            ctrl: false,
            alt: false,
            shift: false,
        },
        key: None,
    };

    /// `modifiers` with `key`, or alone. None when `key` cannot be bound,
    /// or when there is neither a key nor a modifier.
    pub(crate) fn new(modifiers: Modifiers, key: Option<KeyCode>) -> Option<Self> {
        match key {
            Some(key) => name_of(key).map(|_| Self {
                modifiers,
                key: Some(key),
            }),
            None => modifiers.any().then_some(Self {
                modifiers,
                key: None,
            }),
        }
    }
}

impl fmt::Display for Binding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut parts = Vec::new();
        if self.modifiers.ctrl {
            parts.push("Ctrl");
        }
        if self.modifiers.alt {
            parts.push("Alt");
        }
        if self.modifiers.shift {
            parts.push("Shift");
        }
        if let Some(name) = self.key.and_then(name_of) {
            parts.push(name);
        }
        f.write_str(&parts.join("+"))
    }
}

/// Why the text of a binding cannot be read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("a key binding is written as Ctrl, Alt and Shift in that order, then one key, joined by +")]
pub(crate) struct BindingTextError;

impl TryFrom<String> for Binding {
    type Error = BindingTextError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        text.parse()
    }
}

impl std::str::FromStr for Binding {
    type Err = BindingTextError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let mut modifiers = Modifiers::default();
        let mut key = None;
        // Each modifier at most once, in its order, and the key last.
        let mut rank = 0;
        for part in text.split('+') {
            if key.is_some() {
                return Err(BindingTextError);
            }
            let (place, flag) = match part {
                "Ctrl" => (1, &mut modifiers.ctrl),
                "Alt" => (2, &mut modifiers.alt),
                "Shift" => (3, &mut modifiers.shift),
                name => {
                    key = Some(key_named(name).ok_or(BindingTextError)?);
                    continue;
                }
            };
            if place <= rank {
                return Err(BindingTextError);
            }
            rank = place;
            *flag = true;
        }
        Self::new(modifiers, key).ok_or(BindingTextError)
    }
}

/// An action of the client that a key does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ClientAction {
    NextWindowMode,
    LetGoPointer,
    ShowOverlay,
    /// Saves the instant replay (#207).
    SaveReplay,
    /// Saves a screenshot (#208).
    SaveScreenshot,
    /// Mutes or unmutes the sound (#215).
    Mute,
}

impl ClientAction {
    /// Every action, in the order the settings show them.
    pub(crate) const ALL: [Self; 6] = [
        Self::NextWindowMode,
        Self::LetGoPointer,
        Self::ShowOverlay,
        Self::SaveReplay,
        Self::SaveScreenshot,
        Self::Mute,
    ];

    /// The action as the settings name it.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::NextWindowMode => "Next window mode",
            Self::LetGoPointer => "Let go of the pointer",
            Self::ShowOverlay => "Show or hide the delay overlay",
            Self::SaveReplay => "Save an instant replay",
            Self::SaveScreenshot => "Save a screenshot",
            Self::Mute => "Mute the sound",
        }
    }

    /// The binding the action has by default.
    pub(crate) fn default_binding(self) -> Binding {
        match self {
            Self::NextWindowMode => Binding {
                modifiers: Modifiers::default(),
                key: Some(KeyCode::F11),
            },
            Self::LetGoPointer => Binding {
                modifiers: Modifiers {
                    ctrl: true,
                    alt: true,
                    shift: false,
                },
                key: None,
            },
            Self::ShowOverlay => Binding {
                modifiers: Modifiers::default(),
                key: Some(KeyCode::F3),
            },
            Self::SaveReplay => Binding {
                modifiers: Modifiers::default(),
                key: Some(KeyCode::F9),
            },
            Self::SaveScreenshot => Binding {
                modifiers: Modifiers::default(),
                key: Some(KeyCode::F12),
            },
            Self::Mute => Binding {
                modifiers: Modifiers::default(),
                key: Some(KeyCode::F8),
            },
        }
    }

    /// The keys the action takes, in order, when the configuration file
    /// names none: the first that no other action has. Only the actions
    /// added after files with other keys existed have them (#207, #208,
    /// #215).
    fn fallback_keys(self) -> &'static [KeyCode] {
        match self {
            Self::SaveReplay => &REPLAY_KEYS,
            Self::SaveScreenshot => &SCREENSHOT_KEYS,
            Self::Mute => &MUTE_KEYS,
            Self::NextWindowMode | Self::LetGoPointer | Self::ShowOverlay => &[],
        }
    }
}

/// The keys the replay takes, in order, when the configuration file names
/// none and another action already has F9 (#207): the first that no other
/// action has.
const REPLAY_KEYS: [KeyCode; 10] = [
    KeyCode::F9,
    KeyCode::F8,
    KeyCode::F7,
    KeyCode::F6,
    KeyCode::F5,
    KeyCode::F4,
    KeyCode::F3,
    KeyCode::F2,
    KeyCode::F1,
    KeyCode::F12,
];

/// The keys the screenshot takes, in order, when the configuration file
/// names none and another action already has F12 (#208).
const SCREENSHOT_KEYS: [KeyCode; 12] = [
    KeyCode::F12,
    KeyCode::F11,
    KeyCode::F10,
    KeyCode::F9,
    KeyCode::F8,
    KeyCode::F7,
    KeyCode::F6,
    KeyCode::F5,
    KeyCode::F4,
    KeyCode::F3,
    KeyCode::F2,
    KeyCode::F1,
];

/// The keys the mute takes, in order, when the configuration file names
/// none and another action already has F8 (#215).
const MUTE_KEYS: [KeyCode; 12] = [
    KeyCode::F8,
    KeyCode::F7,
    KeyCode::F6,
    KeyCode::F5,
    KeyCode::F4,
    KeyCode::F3,
    KeyCode::F2,
    KeyCode::F1,
    KeyCode::F10,
    KeyCode::F9,
    KeyCode::F11,
    KeyCode::F12,
];

/// The binding of each action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyBindings {
    pub(crate) window_mode: Binding,
    pub(crate) let_go_pointer: Binding,
    pub(crate) show_overlay: Binding,
    pub(crate) save_replay: Binding,
    pub(crate) save_screenshot: Binding,
    pub(crate) mute: Binding,
}

impl Default for KeyBindings {
    fn default() -> Self {
        Self {
            window_mode: ClientAction::NextWindowMode.default_binding(),
            let_go_pointer: ClientAction::LetGoPointer.default_binding(),
            show_overlay: ClientAction::ShowOverlay.default_binding(),
            save_replay: ClientAction::SaveReplay.default_binding(),
            save_screenshot: ClientAction::SaveScreenshot.default_binding(),
            mute: ClientAction::Mute.default_binding(),
        }
    }
}

/// Why a set of bindings cannot be used: two actions have the same one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct KeysError(ClientAction, ClientAction);

impl KeysError {
    /// The line that the settings screen shows.
    pub(crate) fn line(self) -> &'static str {
        use ClientAction::{
            LetGoPointer, Mute, NextWindowMode, SaveReplay, SaveScreenshot, ShowOverlay,
        };
        match (self.0, self.1) {
            (NextWindowMode, LetGoPointer) | (LetGoPointer, NextWindowMode) => {
                "Next window mode and Let go of the pointer have the same key."
            }
            (NextWindowMode, ShowOverlay) | (ShowOverlay, NextWindowMode) => {
                "Next window mode and Show or hide the delay overlay have the same key."
            }
            (LetGoPointer, ShowOverlay) | (ShowOverlay, LetGoPointer) => {
                "Let go of the pointer and Show or hide the delay overlay have the same key."
            }
            (NextWindowMode, SaveReplay) | (SaveReplay, NextWindowMode) => {
                "Next window mode and Save an instant replay have the same key."
            }
            (LetGoPointer, SaveReplay) | (SaveReplay, LetGoPointer) => {
                "Let go of the pointer and Save an instant replay have the same key."
            }
            (ShowOverlay, SaveReplay) | (SaveReplay, ShowOverlay) => {
                "Show or hide the delay overlay and Save an instant replay have the same key."
            }
            (NextWindowMode, SaveScreenshot) | (SaveScreenshot, NextWindowMode) => {
                "Next window mode and Save a screenshot have the same key."
            }
            (LetGoPointer, SaveScreenshot) | (SaveScreenshot, LetGoPointer) => {
                "Let go of the pointer and Save a screenshot have the same key."
            }
            (ShowOverlay, SaveScreenshot) | (SaveScreenshot, ShowOverlay) => {
                "Show or hide the delay overlay and Save a screenshot have the same key."
            }
            (SaveReplay, SaveScreenshot) | (SaveScreenshot, SaveReplay) => {
                "Save an instant replay and Save a screenshot have the same key."
            }
            (NextWindowMode, Mute) | (Mute, NextWindowMode) => {
                "Next window mode and Mute the sound have the same key."
            }
            (LetGoPointer, Mute) | (Mute, LetGoPointer) => {
                "Let go of the pointer and Mute the sound have the same key."
            }
            (ShowOverlay, Mute) | (Mute, ShowOverlay) => {
                "Show or hide the delay overlay and Mute the sound have the same key."
            }
            (SaveReplay, Mute) | (Mute, SaveReplay) => {
                "Save an instant replay and Mute the sound have the same key."
            }
            (SaveScreenshot, Mute) | (Mute, SaveScreenshot) => {
                "Save a screenshot and Mute the sound have the same key."
            }
            // `check` never pairs an action with itself.
            _ => "Two actions have the same key.",
        }
    }
}

impl fmt::Display for KeysError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.line())
    }
}

impl std::error::Error for KeysError {}

impl KeyBindings {
    /// The binding of `action`.
    pub(crate) fn of(&self, action: ClientAction) -> Binding {
        match action {
            ClientAction::NextWindowMode => self.window_mode,
            ClientAction::LetGoPointer => self.let_go_pointer,
            ClientAction::ShowOverlay => self.show_overlay,
            ClientAction::SaveReplay => self.save_replay,
            ClientAction::SaveScreenshot => self.save_screenshot,
            ClientAction::Mute => self.mute,
        }
    }

    /// The key of `action` when the configuration file names none: the
    /// first of its fallback keys that no other action has, so that a file
    /// that gave that key to another action before `action` existed still
    /// loads (#207, #208). Its default when it has no such keys.
    pub(crate) fn free_binding(&self, action: ClientAction) -> Binding {
        let taken: Vec<Binding> = ClientAction::ALL
            .into_iter()
            .filter(|&other| other != action)
            .map(|other| self.of(other))
            .collect();
        action
            .fallback_keys()
            .iter()
            .map(|&key| Binding {
                modifiers: Modifiers::default(),
                key: Some(key),
            })
            .find(|binding| !taken.contains(binding))
            // Five other actions cannot take all ten keys.
            .unwrap_or_else(|| action.default_binding())
    }

    /// Whether the key named `name`, pressed alone, does one of the
    /// client's actions, so that the virtual pad would never get it (#202).
    pub(crate) fn act_on_key_alone(&self, name: &str) -> bool {
        ClientAction::ALL.into_iter().any(|action| {
            let binding = self.of(action);
            !binding.modifiers.any() && binding.key.and_then(name_of) == Some(name)
        })
    }

    /// Gives `action` `binding`.
    pub(crate) fn set(&mut self, action: ClientAction, binding: Binding) {
        match action {
            ClientAction::NextWindowMode => self.window_mode = binding,
            ClientAction::LetGoPointer => self.let_go_pointer = binding,
            ClientAction::ShowOverlay => self.show_overlay = binding,
            ClientAction::SaveReplay => self.save_replay = binding,
            ClientAction::SaveScreenshot => self.save_screenshot = binding,
            ClientAction::Mute => self.mute = binding,
        }
    }

    /// Whether every action has its own binding.
    pub(crate) fn check(&self) -> Result<(), KeysError> {
        for (index, &action) in ClientAction::ALL.iter().enumerate() {
            if let Some(&other) = ClientAction::ALL[index + 1..]
                .iter()
                .find(|&&other| self.of(other) == self.of(action))
            {
                return Err(KeysError(action, other));
            }
        }
        Ok(())
    }
}

/// Which modifier `key` is: its place among those held, and which
/// modifier it gives. None for any other key.
fn modifier_place(key: KeyCode) -> Option<usize> {
    match key {
        KeyCode::ControlLeft => Some(0),
        KeyCode::ControlRight => Some(1),
        KeyCode::AltLeft => Some(2),
        KeyCode::AltRight => Some(3),
        KeyCode::ShiftLeft => Some(4),
        KeyCode::ShiftRight => Some(5),
        _ => None,
    }
}

/// The modifier keys held, from the window's key events.
#[derive(Debug, Default, Clone, Copy)]
struct HeldModifiers([bool; 6]);

impl HeldModifiers {
    /// Notes `key` pressed or released. False when it is no modifier.
    fn note(&mut self, key: KeyCode, pressed: bool) -> bool {
        match modifier_place(key) {
            Some(place) => {
                self.0[place] = pressed;
                true
            }
            None => false,
        }
    }

    fn modifiers(self) -> Modifiers {
        let [
            ctrl_left,
            ctrl_right,
            alt_left,
            alt_right,
            shift_left,
            shift_right,
        ] = self.0;
        Modifiers {
            ctrl: ctrl_left || ctrl_right,
            alt: alt_left || alt_right,
            shift: shift_left || shift_right,
        }
    }
}

/// What a key event is to the client.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum KeyUse {
    /// The event makes `action` act; it is not sent.
    Act(ClientAction),
    /// The event belongs to a key that made an action act; it is not sent.
    Held,
    /// The event is not the client's.
    Pass,
}

/// Turns the window's key events into the client's actions.
#[derive(Debug, Default)]
pub(crate) struct KeyWatch {
    held: HeldModifiers,
    /// The key whose press made an action act, until its release.
    acting: Option<KeyCode>,
}

impl KeyWatch {
    /// What `key` pressed or released is, with `bindings`.
    pub(crate) fn key(
        &mut self,
        bindings: &KeyBindings,
        key: KeyCode,
        pressed: bool,
        repeat: bool,
    ) -> KeyUse {
        let is_modifier = self.held.note(key, pressed);
        if self.acting == Some(key) {
            if !pressed {
                self.acting = None;
            }
            return KeyUse::Held;
        }
        if !pressed || repeat {
            return KeyUse::Pass;
        }
        let pressed_binding = Binding {
            modifiers: self.held.modifiers(),
            key: (!is_modifier).then_some(key),
        };
        match ClientAction::ALL
            .into_iter()
            .find(|&action| bindings.of(action) == pressed_binding)
        {
            Some(action) => {
                self.acting = Some(key);
                KeyUse::Act(action)
            }
            None => KeyUse::Pass,
        }
    }

    /// The window lost focus: no key is held.
    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }
}

/// Where the setting of a binding is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CaptureStep {
    Waiting,
    Done(Binding),
    Cancelled,
}

/// A binding being set from the keys pressed.
#[derive(Debug, Default)]
pub(crate) struct Capture {
    held: HeldModifiers,
    /// The most modifiers held at once since the setting began.
    largest: Modifiers,
}

impl Capture {
    /// Where the setting is after `key` pressed or released.
    pub(crate) fn key(&mut self, key: KeyCode, pressed: bool, repeat: bool) -> CaptureStep {
        if self.held.note(key, pressed) {
            let modifiers = self.held.modifiers();
            self.largest = self.largest.union(modifiers);
            if !pressed && !modifiers.any() && self.largest.any() {
                return Binding::new(self.largest, None)
                    .map_or(CaptureStep::Waiting, CaptureStep::Done);
            }
            return CaptureStep::Waiting;
        }
        if !pressed || repeat {
            return CaptureStep::Waiting;
        }
        let modifiers = self.held.modifiers();
        if key == KeyCode::Escape && !modifiers.any() {
            return CaptureStep::Cancelled;
        }
        Binding::new(modifiers, Some(key)).map_or(CaptureStep::Waiting, CaptureStep::Done)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CTRL_ALT: Modifiers = Modifiers {
        ctrl: true,
        alt: true,
        shift: false,
    };

    fn bound(modifiers: Modifiers, key: Option<KeyCode>) -> Binding {
        Binding::new(modifiers, key).unwrap()
    }

    #[test]
    fn the_pad_takes_the_bindable_keys_escape_and_the_modifiers() {
        assert_eq!(pad_key_name(KeyCode::KeyW), Some("KeyW"));
        assert_eq!(pad_key_name(KeyCode::Escape), Some("Escape"));
        assert_eq!(pad_key_name(KeyCode::ShiftLeft), Some("ShiftLeft"));
        assert_eq!(pad_key_name(KeyCode::SuperLeft), None);

        assert!(is_pad_key("Space"));
        assert!(is_pad_key("ControlRight"));
        assert!(!is_pad_key("SuperLeft"));
        assert!(!is_pad_key("space"));
    }

    #[test]
    fn only_a_key_bound_alone_acts_on_its_own() {
        let mut keys = KeyBindings::default();
        keys.set(
            ClientAction::ShowOverlay,
            bound(CTRL_ALT, Some(KeyCode::KeyO)),
        );

        assert!(keys.act_on_key_alone("F11"));
        assert!(!keys.act_on_key_alone("F3"));
        assert!(!keys.act_on_key_alone("KeyO"));
        assert!(!keys.act_on_key_alone("ControlLeft"));
    }

    #[test]
    fn each_name_is_the_one_winit_gives_the_key() {
        for (key, name) in BINDABLE {
            assert_eq!(format!("{key:?}"), *name);
        }
        assert_eq!(name_of(KeyCode::Escape), None);
        assert_eq!(name_of(KeyCode::ControlLeft), None);
    }

    #[test]
    fn a_binding_is_written_and_read_the_same_way() {
        for text in [
            "F11",
            "Ctrl+Alt",
            "Ctrl+Shift+KeyP",
            "Alt+Shift",
            "Shift+Digit1",
        ] {
            let binding: Binding = text.parse().unwrap();
            assert_eq!(binding.to_string(), text);
        }
        assert_eq!(KeyBindings::default().window_mode.to_string(), "F11");
        assert_eq!(
            KeyBindings::default().let_go_pointer.to_string(),
            "Ctrl+Alt"
        );
    }

    #[test]
    fn bad_text_is_refused() {
        for text in [
            "",
            "f11",
            "Alt+Ctrl",
            "Ctrl+Ctrl",
            "F11+Ctrl",
            "KeyA+KeyB",
            "Escape",
            "Ctrl+",
            "Super",
        ] {
            assert_eq!(text.parse::<Binding>(), Err(BindingTextError), "{text}");
        }
    }

    #[test]
    fn two_actions_on_one_binding_are_refused() {
        assert_eq!(KeyBindings::default().check(), Ok(()));
        assert_eq!(KeyBindings::default().show_overlay.to_string(), "F3");
        for (first, second, line) in [
            (
                ClientAction::NextWindowMode,
                ClientAction::LetGoPointer,
                "Next window mode and Let go of the pointer have the same key.",
            ),
            (
                ClientAction::NextWindowMode,
                ClientAction::ShowOverlay,
                "Next window mode and Show or hide the delay overlay have the same key.",
            ),
            (
                ClientAction::LetGoPointer,
                ClientAction::ShowOverlay,
                "Let go of the pointer and Show or hide the delay overlay have the same key.",
            ),
            (
                ClientAction::NextWindowMode,
                ClientAction::SaveReplay,
                "Next window mode and Save an instant replay have the same key.",
            ),
            (
                ClientAction::LetGoPointer,
                ClientAction::SaveReplay,
                "Let go of the pointer and Save an instant replay have the same key.",
            ),
            (
                ClientAction::ShowOverlay,
                ClientAction::SaveReplay,
                "Show or hide the delay overlay and Save an instant replay have the same key.",
            ),
        ] {
            let mut keys = KeyBindings::default();
            keys.set(second, keys.of(first));
            assert_eq!(keys.check().unwrap_err().to_string(), line);
        }
    }

    #[test]
    fn every_pair_of_actions_has_a_line_that_names_both() {
        for (index, &first) in ClientAction::ALL.iter().enumerate() {
            for &second in &ClientAction::ALL[index + 1..] {
                let line = KeysError(first, second).line();

                assert_eq!(
                    line,
                    format!("{} and {} have the same key.", first.name(), second.name()),
                );
                assert_eq!(KeysError(second, first).line(), line);
            }
        }
    }

    #[test]
    fn the_replay_takes_f9_else_the_next_free_function_key() {
        let replay = ClientAction::SaveReplay;
        assert_eq!(KeyBindings::default().save_replay.to_string(), "F9");
        assert_eq!(
            KeyBindings::default().free_binding(replay).to_string(),
            "F9"
        );
        // Without the mute's key, as when the configuration loads (#215).
        let mut keys = KeyBindings {
            show_overlay: "F9".parse().unwrap(),
            mute: Binding::NONE,
            ..KeyBindings::default()
        };
        assert_eq!(keys.free_binding(replay).to_string(), "F8");
        keys.window_mode = "F8".parse().unwrap();
        assert_eq!(keys.free_binding(replay).to_string(), "F7");
        // A binding with a modifier leaves the key alone free.
        keys.let_go_pointer = "Ctrl+F7".parse().unwrap();
        assert_eq!(keys.free_binding(replay).to_string(), "F7");
        // Nor does the replay take the screenshot's key.
        keys.save_screenshot = "F7".parse().unwrap();
        assert_eq!(keys.free_binding(replay).to_string(), "F6");
    }

    #[test]
    fn the_screenshot_takes_f12_else_the_next_free_function_key() {
        let screenshot = ClientAction::SaveScreenshot;
        assert_eq!(KeyBindings::default().save_screenshot.to_string(), "F12");
        assert_eq!(
            KeyBindings::default().free_binding(screenshot).to_string(),
            "F12"
        );
        let mut keys = KeyBindings {
            show_overlay: "F12".parse().unwrap(),
            ..KeyBindings::default()
        };
        // F11 is the window mode's by default.
        assert_eq!(keys.free_binding(screenshot).to_string(), "F10");
        keys.save_replay = "F10".parse().unwrap();
        assert_eq!(keys.free_binding(screenshot).to_string(), "F9");
    }

    #[test]
    fn the_first_actions_have_no_fallback_keys() {
        let keys = KeyBindings {
            show_overlay: "F11".parse().unwrap(),
            ..KeyBindings::default()
        };

        assert_eq!(
            keys.free_binding(ClientAction::NextWindowMode).to_string(),
            "F11"
        );
    }

    #[test]
    fn the_overlay_acts_from_its_binding() {
        let keys = KeyBindings {
            show_overlay: "Ctrl+KeyO".parse().unwrap(),
            ..KeyBindings::default()
        };
        let mut watch = KeyWatch::default();

        assert_eq!(watch.key(&keys, KeyCode::F3, true, false), KeyUse::Pass);
        watch.key(&keys, KeyCode::ControlLeft, true, false);
        assert_eq!(
            watch.key(&keys, KeyCode::KeyO, true, false),
            KeyUse::Act(ClientAction::ShowOverlay)
        );
    }

    #[test]
    fn a_key_acts_only_with_exactly_its_modifiers_and_not_on_a_repeat() {
        let keys = KeyBindings::default();
        let mut watch = KeyWatch::default();

        assert_eq!(
            watch.key(&keys, KeyCode::F11, true, false),
            KeyUse::Act(ClientAction::NextWindowMode)
        );
        assert_eq!(watch.key(&keys, KeyCode::F11, true, true), KeyUse::Held);
        assert_eq!(watch.key(&keys, KeyCode::F11, false, false), KeyUse::Held);

        assert_eq!(
            watch.key(&keys, KeyCode::ShiftLeft, true, false),
            KeyUse::Pass
        );
        assert_eq!(watch.key(&keys, KeyCode::F11, true, false), KeyUse::Pass);
        assert_eq!(watch.key(&keys, KeyCode::F11, false, false), KeyUse::Pass);
        assert_eq!(
            watch.key(&keys, KeyCode::ShiftLeft, false, false),
            KeyUse::Pass
        );

        assert_eq!(watch.key(&keys, KeyCode::KeyA, true, false), KeyUse::Pass);
    }

    #[test]
    fn modifiers_alone_act_when_the_last_is_pressed() {
        let keys = KeyBindings::default();
        let mut watch = KeyWatch::default();

        assert_eq!(
            watch.key(&keys, KeyCode::AltRight, true, false),
            KeyUse::Pass
        );
        assert_eq!(
            watch.key(&keys, KeyCode::ControlLeft, true, false),
            KeyUse::Act(ClientAction::LetGoPointer)
        );
        assert_eq!(
            watch.key(&keys, KeyCode::ControlLeft, false, false),
            KeyUse::Held
        );
        assert_eq!(
            watch.key(&keys, KeyCode::AltRight, false, false),
            KeyUse::Pass
        );
    }

    #[test]
    fn a_key_with_modifiers_acts_and_clearing_forgets_them() {
        let keys = KeyBindings {
            window_mode: "Ctrl+KeyM".parse().unwrap(),
            ..KeyBindings::default()
        };
        let mut watch = KeyWatch::default();

        watch.key(&keys, KeyCode::ControlRight, true, false);
        assert_eq!(
            watch.key(&keys, KeyCode::KeyM, true, false),
            KeyUse::Act(ClientAction::NextWindowMode)
        );
        watch.clear();
        assert_eq!(watch.key(&keys, KeyCode::KeyM, true, false), KeyUse::Pass);
    }

    #[test]
    fn a_binding_is_set_by_a_key_with_the_modifiers_held() {
        let mut capture = Capture::default();

        assert_eq!(
            capture.key(KeyCode::ShiftLeft, true, false),
            CaptureStep::Waiting
        );
        assert_eq!(
            capture.key(KeyCode::Escape, true, false),
            CaptureStep::Waiting
        );
        assert_eq!(
            capture.key(KeyCode::KeyP, true, false),
            CaptureStep::Done(bound(
                Modifiers {
                    shift: true,
                    ..Modifiers::default()
                },
                Some(KeyCode::KeyP)
            ))
        );
    }

    #[test]
    fn modifiers_alone_are_set_when_all_are_released() {
        let mut capture = Capture::default();

        capture.key(KeyCode::ControlLeft, true, false);
        capture.key(KeyCode::AltLeft, true, false);
        assert_eq!(
            capture.key(KeyCode::AltLeft, false, false),
            CaptureStep::Waiting
        );
        assert_eq!(
            capture.key(KeyCode::ControlLeft, false, false),
            CaptureStep::Done(bound(CTRL_ALT, None))
        );
    }

    #[test]
    fn escape_cancels_and_an_unbindable_key_is_ignored() {
        let mut capture = Capture::default();

        assert_eq!(
            capture.key(KeyCode::SuperLeft, true, false),
            CaptureStep::Waiting
        );
        assert_eq!(
            capture.key(KeyCode::SuperLeft, false, false),
            CaptureStep::Waiting
        );
        assert_eq!(
            capture.key(KeyCode::Escape, true, false),
            CaptureStep::Cancelled
        );
    }
}
