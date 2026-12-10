# T108: Keyboard and mouse input

## Spec

[spec-TASK-108](../specs/spec-TASK-108.md). T123 is folded into this task.

## Work carried out

1. **Reports.** `crates/input/src/keyboard_mouse.rs` holds `KeyChange`, `MouseChange` and `KeyboardMouseInput`. `InputPacketWriter` gets `keyboard_report` (type 64) and `mouse_report` (type 32), in the reference's layout, sharing one header and one sequence with `gamepad_report`. `NOTICE` gets entry 21.
2. **Key state.** `KeyState` in the same file sends a press of a key not held and a release of a key held. Ctrl with Alt, in either order, lets the pointer go, releases every held key and is not sent.
3. **Choice.** `DeviceChoice::KeyboardMouse` follows no controller. `input_choice` gives it for the exact name `keyboard and mouse`, from `--input-device` or `input_device`.
4. **Key codes.** `crates/app/src/virtual_keys.rs` maps `winit` key codes to virtual-key codes. Each code is checked by a test against the archived excerpt of Microsoft's table, `research/sources/ms-learn-virtual-key-codes-2026-12-10.md`, which this task added and indexed.
5. **Window and session.** `crates/app/src/keyboard_mouse_window.rs` turns the window's keys, buttons, raw mouse movement (doubled) and loss of focus into changes, and holds the pointer on a click (`Locked`, or `Confined` where refused). `play.rs` creates it when keyboard and mouse are chosen and passes the receiver to the session through `GamepadChannel::keyboard_mouse`. `GamepadLink` attaches index 1 with `gamepadChanged` once, before the first report, and sends the queued changes in reports of at most 255 frames.
6. **Documents.** The feature's description and status in `docs/features.md`, the setting's value in `docs/data.md`, T108 and T123 in phase 7, each with a revision row.

## Deviations from the spec

- Unit 5's tests go further than the spec named: besides `GamepadLink`, the window's behaviour is tested through a `Pointer` trait over `winit`'s `Window` with a fake, and one scripted session test in `crates/app/tests/record.rs` checks the attach message and both reports end to end. The trait is the one abstraction added; it exists so the pointer hold can be tested without a window.
- Also not in the spec: a hold the system refuses is logged as a warning, and the next click tries again. The keys are never logged, because what is typed may be a password.
- Unit 6's mouse check did not pass as hoped: the console showed no pointer and did nothing with the mouse on the dashboard, as in T107. The client sends the frames; whether the console acts on them anywhere is not known.

## Verification

- `cargo fmt --all --check` and `cargo clippy --workspace --all-targets --locked -- -D warnings` pass.
- `cargo test --workspace --locked`: 431 passed, 0 failed, 4 ignored (405 before; 26 new).
- The owner's check on Linux with `play --input-device "keyboard and mouse"`: arrows, Enter, Escape and typing work; the controller does nothing; a click holds the pointer, Ctrl and Alt let it go; F3 toggles the overlay. The mouse has no effect on the console.
- The session's log showed the keyboard and mouse attached at index 1, no controller followed and no warning; it was deleted afterwards.
- Unverified: the mouse in a game that supports mouse and keyboard; the pointer hold on Windows.

## Follow-up

- Whether the console acts on mouse frames at all, for example in a game that supports mouse and keyboard. No task is added until the owner decides.
