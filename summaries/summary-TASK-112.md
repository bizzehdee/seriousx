# T112: Key bindings

## Spec

[spec-TASK-112](../specs/spec-TASK-112.md)

## Work carried out

1. **Bindings.** New `crates/app/src/key_bindings.rs`: the bindable keys with their `winit` names; `Binding` (Ctrl, Alt and Shift with one key or none), written and read as `Ctrl+Alt+Shift+Key`; `ClientAction` with its names and defaults; `KeyBindings` and its check for two actions on one binding or a binding on F3; `KeyWatch`, which turns key events into actions from the modifier keys held and holds back the acting key's repeats and release; `Capture`, which sets a binding from the keys pressed. Ten tests.
2. **File.** `config.rs`: the `[keys]` table (`window_mode`, `let_go_pointer`), checked together, so that a duplicate or F3 makes the file invalid. `config_edit.rs`: `Settings.keys`, written, or removed at the default. `cli.rs`: the options carry the bindings to the window. Two tests in `config.rs`, and the file-writing tests extended.
3. **Window.** `play.rs`: the window thread matches key events with `KeyWatch` in place of the fixed F11, and `ToWindow::SetKeys` applies saved bindings. While a binding is being set, `capture_key` takes key events before egui, the actions and the console, and gives the end to the draw thread through `WindowState`. `seriousx-input`'s `KeyState` no longer acts on Ctrl with Alt; `WindowKeyboardMouse::release_all` (formerly `focus_lost`) releases the keys held and lets the pointer go for the action. Tests updated in both crates.
4. **Screen.** `settings_screen.rs`: the "Keys" part with a button and "Default" per action, and the refusals on Save; `screens.rs`: starting and ending the setting of a binding. Three tests.
5. **Documents.** `docs/features.md` with a revision row: the settings window, the window modes and keyboard and mouse input; the learning `.learnings/key-capture-skips-egui.md`.

## Deviations from the spec

- `KeyState::key` in `seriousx-input` now gives the one change to send, or none, in place of a `KeyOutcome` with `let_go`; `KeyOutcome` is gone. The spec named only the move of letting go.
- `docs/features.md`'s window modes said "Status: planned (M7)." after T110 was done; corrected here.
- Save leaves an empty table behind when it removes the last key of `[input]` or `[keys]`. An empty table reads as the defaults; seen in the owner's file after reverting.

## Verification

- `cargo fmt --all --check` and `cargo clippy --workspace --all-targets --locked -- -D warnings` pass.
- `cargo test --workspace --locked`: 570 passed, 0 failed, 4 ignored (556 before; 14 new, and 3 rewritten).
- The owner, on GNOME (Wayland): set the window mode to F10, and it worked; then "all worked" for the rest of the check, and every binding was set back to the default. The configuration file afterwards had an empty `[keys]` table. The log of the run that the agent started had two saves and three sessions with no warning or error, and no keyboard and mouse session; the refusals are not logged. The log was deleted.

## Follow-up

- Empty tables left by Save, as above: a fix if the owner wants one.
