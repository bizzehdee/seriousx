# T108: Keyboard and mouse input

## Source

- Phase document: [Phase 7](../tasks/task_phase_7.md). T123 is folded into this task.
- Features served: [Keyboard and mouse input](../docs/features.md#keyboard-and-mouse-input). The setting is in [Data](../docs/data.md).
- Decision record: [M6 keyboard and mouse](../docs/decisions/m6-keyboard-mouse.md), with the reference's layout and the T107 experiment.
- Owner's decisions of 2026-12-10: keyboard and mouse are chosen with `input_device = "keyboard and mouse"` or `--input-device "keyboard and mouse"`, and then no controller's input is sent; every key with a Windows virtual-key code is sent except F3 and F11; a click holds the pointer in the window, and Ctrl and Alt pressed together let it go and are not sent; the wheel is not sent.
- Key codes: the archived excerpt `research/sources/ms-learn-virtual-key-codes-2026-12-10.md`.

## Scope

In scope:

- Keyboard and mouse reports in `input`, ported from the reference, with a `NOTICE` entry.
- The key state that holds the keys sent as pressed, recognises Ctrl and Alt together, and releases every held key.
- The mapping from `winit` key codes to virtual-key codes in `app`.
- The choice `keyboard and mouse` in `DeviceChoice`, the configuration and the option.
- The window's keys, pointer hold and mouse in `play`, and their path to the session.

Out of scope:

- The wheel.
- Changing the keys F3, F11 or Ctrl and Alt: key bindings are T112 and T119.
- Sending keyboard and mouse beside a controller.
- An absolute pointer (relative 1 in the reference's comment).

## Units of work

1. **Reports in `input`.** In a new `crates/input/src/keyboard_mouse.rs`: `KeyChange { code: u8, pressed: bool }` and `MouseChange { dx: i32, dy: i32, buttons: u8 }`, and `KeyboardMouseInput` with a `Key(KeyChange)` and a `Mouse(MouseChange)` variant. `InputPacketWriter` gets `keyboard_report(&[KeyChange], now) -> Option<Vec<u8>>` (report type 64; a count byte, then per change the kind 2, 1 or 0 for pressed, the code) and `mouse_report(&[MouseChange], now) -> Option<Vec<u8>>` (report type 32; a count byte, then per change X, Y and two wheel values of 0 as 32-bit little-endian two's complement, the buttons, and 0 for relative), each with the same header and sequence as `gamepad_report`, no packet for no change, and at most 255 changes to a packet. `NOTICE` gets entry 21 for the two sections. Tests: the exact bytes of a keyboard report with two changes and of a mouse report with a negative movement; the sequence counts on across gamepad, keyboard and mouse reports; no change gives no packet. Done when these pass.
2. **Key state in `input`.** `KeyState` holds the codes sent as pressed. `key(code, pressed)` returns what to send and whether to let go of the pointer: a press of a key not held, or a release of a key held, is sent; a repeated press or a release of a key not held is not; when Ctrl (0x11) is pressed while Alt (0x12) is held, or Alt while Ctrl is held, the press is not sent, the pointer is let go, and a release of every held key is sent; the release of that unsent key later sends nothing. `release_all()` returns a release of every held key and empties the state. Tests: a press and its release; a repeated press; Ctrl then Alt; Alt then Ctrl; `release_all`. Done when these pass.
3. **Choice and setting.** `DeviceChoice` gets `KeyboardMouse`, with which `chosen` follows no device. `input_choice` in `crates/app/src/cli.rs` gives `KeyboardMouse` for the name `keyboard and mouse`, exactly, from the option or the configuration. Tests: `chosen` with `KeyboardMouse` and a controller gives none; `input_choice` for the option and for the configuration. Done when these pass.
4. **Key codes in `app`.** A new `crates/app/src/virtual_keys.rs` maps `winit`'s `KeyCode` to the virtual-key code for: letters, digits, F1 to F24 except F3 and F11, the numeric keypad digits and its multiply, add, subtract, decimal and divide keys, Backspace, Tab, Enter (and the keypad's Enter), Shift, Control and Alt (left and right each to the generic 0x10, 0x11 and 0x12, as a browser's `keyCode` gives them), Pause, Caps Lock, Escape, Space, Page Up, Page Down, End, Home, the arrows, Print Screen, Insert, Delete, the left and right Windows keys, the context menu key, Num Lock, Scroll Lock, and the punctuation keys `VK_OEM_1` to `VK_OEM_7` and `VK_OEM_102`, `VK_OEM_PLUS`, `VK_OEM_COMMA`, `VK_OEM_MINUS` and `VK_OEM_PERIOD` by their US positions. Tests: each mapped code and its constant appear on one row of the archived excerpt; F3 and F11 map to nothing. Done when these pass.
5. **Window and session.** In `crates/app/src/play.rs`, with `KeyboardMouse` chosen, the window sends its events to the session over a channel: each key press and release through `KeyState`, F3 still toggling the overlay and F11 reserved, neither sent; the first button press of the mouse holds the pointer (`CursorGrabMode::Locked`, or `Confined` where that fails) and hides it, and is not sent; while held, `DeviceEvent::MouseMotion` is sent as twice its movement, rounded, as the reference doubles it, and each button change as the left, right and middle bits 1, 2 and 4; Ctrl and Alt together let the pointer go, as `KeyState` says; losing focus sends `release_all`, a mouse change with no buttons, and lets the pointer go. In `crates/app/src/live_session.rs` and `crates/app/src/gamepad_link.rs`, the session attaches the keyboard and mouse at index 1 with `gamepadChanged` before their first report, and sends the changes queued since the last flush as one keyboard and one mouse report. Tests: `GamepadLink` announces index 1 once and then sends the reports, with a fake transport. Done when these pass and the workspace checks pass.
6. **Documents and owner check.** The status of Keyboard and mouse input in `docs/features.md` with its revision row. The owner runs `play --input-device "keyboard and mouse"` on the Linux machine: arrows, Enter, Escape and typing on the dashboard; the controller does nothing; a click hides and holds the pointer; Ctrl and Alt let it go; F3 toggles the overlay. Done when the owner reports each.

## Done when

- The tests of units 1 to 5 pass, and `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo test --workspace --locked` pass.
- The owner's check of unit 6 is reported.
- `NOTICE` has the entry, and T108 and T123 are ticked.
