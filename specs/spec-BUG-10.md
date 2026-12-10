# B10: Changing the input device in the settings leaves the window's keyboard and mouse as they were

## Source

- Bug: [B10](../tasks/bugs.md#b10-changing-the-input-device-in-the-settings-leaves-the-windows-keyboard-and-mouse-as-they-were).
- Features served: [Keyboard and mouse input](../docs/features.md#keyboard-and-mouse-input), [Settings window](../docs/features.md#settings-window).
- T111's choice by the owner: the input device applies from the next session.

## Diagnosis

Read from the code, not run. The window thread's `WindowKeyboardMouse`, which sends the window's keys and mouse to a channel, is made in `PlayWindow::open` when `options.input` is keyboard and mouse, and the draw thread's `run_screens` is given the channel's receiver. `save_settings` changes `PlayOptions.input`, which the next session's gamepad reader follows, but neither the window's handler nor the receiver.

## Fix

1. `crates/app/src/play.rs`: when Save changes whether the input device is keyboard and mouse, the draw thread makes a new channel and keeps its receiver, or drops the receiver, and sends the window thread `ToWindow::KeyboardMouse` with the sender or none. The window thread makes a `WindowKeyboardMouse` with the sender, or, given none, releases the keys held, lets the pointer go and drops its handler. Settings are saved only on the picker, when no session holds the receiver.
2. Tests: the draw thread's side, as a function that gives the message for a change and keeps the receiver: none when nothing changes; a sender whose input reaches the kept receiver when keyboard and mouse are chosen; none and no receiver when a controller is chosen.
3. `docs/features.md`'s settings section says the input device applies from the next session already; it needs no change unless the fix changes that.

## Done when

- The tests pass, and `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo test --workspace --locked` pass.
- The owner's check: start `seriousx` with a controller, choose "Keyboard and mouse" in the settings, start a session, and the keys and mouse reach the console; then choose the controller again, start a session, and the controller works while a click no longer hides the pointer.
