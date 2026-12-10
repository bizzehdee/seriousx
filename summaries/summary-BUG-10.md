# B10: Changing the input device in the settings leaves the window's keyboard and mouse as they were

## Spec

[spec-BUG-10](../specs/spec-BUG-10.md)

## Work carried out

1. `crates/app/src/play.rs`: `follow_keyboard_mouse`, called after a successful Save, compares the new input device with the receiver that `run_screens` holds. Choosing keyboard and mouse makes a new channel, keeps its receiver for the next session and gives the sender; choosing a controller drops the receiver. `ToWindow::KeyboardMouse` takes the sender, or none, to the window thread, which makes its `WindowKeyboardMouse` or releases the keys held, lets the pointer go and drops it. The log says which, without keys.
2. Three tests of `follow_keyboard_mouse`: a sender whose input reaches the kept receiver; a controller drops the receiver; the same input device changes nothing.

## Deviations from the spec

None. `docs/features.md` needed no change: its settings section already says the input device applies from the next session.

## Verification

- `cargo fmt --all --check` and `cargo clippy --workspace --all-targets --locked -- -D warnings` pass.
- `cargo test --workspace --locked`: 556 passed, 0 failed, 4 ignored (553 before; 3 new).
- The owner, on GNOME (Wayland): "all works". The log of the run: a session with the controller; Save to keyboard and mouse, after which the window's keyboard and mouse went to the console and the next session attached them, with no gamepad; Save back to the controller, after which they no longer went to the console and the next session followed the pad. No warning or error. The log was deleted.

## Follow-up

None.
