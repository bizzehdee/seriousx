# T112: Key bindings

## Source

- Phase document: [Phase 8](../tasks/task_phase_8.md): key bindings in the settings window: the key of each action of the client, F11 among them, and the keys of the mapping that T107 decides, when it decides one.
- T107 decided that keyboard and mouse reach the console as keyboard and mouse frames, not as a gamepad ([decision record](../docs/decisions/m6-keyboard-mouse.md)), so there is no mapping whose keys need binding.
- The owner's choices, 2026-12-10: the bindable actions are the next window mode (F11) and letting go of the pointer (Ctrl+Alt); the overlay's key (F3) stays fixed until T119, which adds it to the same list. A binding is one key with any of Ctrl, Alt and Shift, or modifiers alone. A binding is set by pressing it, Escape cancels, and each action has "Default". Only two actions on the same key are refused; any other key may be bound, and is then not sent to the console.
- Features served: [Settings window](../docs/features.md#settings-window), [Window modes](../docs/features.md#window-modes), [Keyboard and mouse input](../docs/features.md#keyboard-and-mouse-input).

## Behaviour

- **Actions:** "Next window mode", F11 by default; "Let go of the pointer", Ctrl+Alt by default.
- **A binding** is Ctrl, Alt and Shift in any combination, with one key or with none. With no key it needs at least one modifier. Left and right modifiers are the same. A binding acts when its key is pressed, not repeated, while exactly its modifiers are held (the Windows and Super keys are ignored); a binding of modifiers alone acts when the last of them is pressed while exactly they are held.
- **Keys:** named as `winit` names them, which are the W3C UI Events `code` values (`F11`, `KeyA`, `Digit1`, `ArrowUp`, `NumpadEnter`). The bindable keys are the letters, digits, F1 to F24, the arrows and the editing keys, the punctuation keys, the number pad, Space, Tab, Enter, Backspace, Pause, Print Screen, Scroll Lock, Caps Lock, Num Lock and the Menu key. Escape cannot be bound, as it cancels setting one. A binding is written `Ctrl+Alt+Shift+Key`, in that order, without the modifiers it lacks: `F11`, `Ctrl+Alt`, `Ctrl+Shift+KeyP`. The screen shows the same text.
- **Not sent:** the key press that makes a binding act is not sent to the console, nor its release. A modifier pressed before it was sent, as Ctrl is today before Alt. Letting go of the pointer releases every key held at the console, as today. A key that loses its binding, such as F11 after the window mode moves to F12, is sent if it has a virtual-key code; F3 and F11 have none, so they stay unsent.
- **Where:** bindings act on every screen of the window, in `seriousx` and `seriousx play`, as F11 does today, and not while a text field has focus or while a binding is being set. Letting go of the pointer does something only while keyboard and mouse are the input device.
- **Settings screen:** a "Keys" part with a row per action: its name, a button with the binding, and "Default". Clicking the button shows "Press a key or a combination; Escape cancels". The binding is taken when a key is pressed with the modifiers held then, or, when only modifiers were pressed, when they are all released, as the largest set held. Escape alone, or the window losing focus, cancels. A key that cannot be bound is ignored.
- **Save:** refused with one line when two actions have the same binding, or an action has F3, which shows the delay overlay: "<action> and <action> have the same key." or "F3 shows the delay overlay; choose another key for <action>.". The bindings apply at once.
- **The file:** the `[keys]` table of `seriousx.toml`: `window_mode` and `let_go_pointer`, each a binding as text. A binding at its default removes its key. A binding that cannot be read, two actions on the same binding or a binding on F3 make the file invalid, as an unknown key does today. `seriousx play` reads the table too; there are no flags for it.

## Units of work

1. **Bindings.** New `crates/app/src/key_bindings.rs`: the names of the bindable keys, the binding, its text and its reading; the bindings of the actions, their defaults and the check for the same binding; the matching of key events to an action, from the modifier keys held; and the setting of a binding from key events. Tests: each name is the one `winit` gives the key; text and reading go both ways and refuse bad text; matching with exact modifiers, a repeat, modifiers alone and a release; setting by key, by modifiers alone, cancelled by Escape, an unbindable key ignored.
2. **File.** `config.rs`: the `[keys]` table and its checks; `config_edit.rs`: `Settings` gains the bindings, written or removed; `play.rs`'s options carry the bindings for the window thread. Tests: the table loads; the invalid values are refused; the defaults remove the keys; other keys and comments stay.
3. **Window.** `play.rs`: the window thread matches key events to actions in place of the fixed F11; `ToWindow::SetKeys` applies new bindings. Letting go of the pointer moves from `seriousx-input`'s `KeyState` to the window thread's matching, which tells `WindowKeyboardMouse` to release the keys held and let the pointer go. While a binding is being set, the window thread passes key events to the setting and not to egui, the actions or the console, and gives the result to the draw thread. Tests: `KeyState` no longer acts on Ctrl with Alt; `WindowKeyboardMouse` releases and lets go when told.
4. **Screen.** `settings_screen.rs`: the "Keys" part, its setting and its checks on Save; `play.rs`: Save stores the bindings and sends them to the window thread. Tests: a draft from the stored bindings and back; the refusals on Save; a binding taken from the window thread fills its row.
5. **Documents and owner check.** `docs/features.md` with a revision row: the keys of the window modes and of keyboard and mouse input, and the settings window. The owner, on Linux: sets the window mode to another key and the pointer's to another combination, saves, and both act at once and after a restart; two actions on one key are refused; "Default" restores F11 and Ctrl+Alt. Done when the owner reports it.

## Done when

- The tests pass, and `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo test --workspace --locked` pass.
- The owner's check above is reported.
