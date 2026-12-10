# B3: The controller gives no input on Linux when a keyboard also reports itself as a joystick

## Source

- Bug entry: [B3 in tasks/bugs.md](../tasks/bugs.md).
- Root cause: `Gamepads::new` in `crates/input/src/gamepads.rs` follows the first gamepad that `gilrs` lists, and `next_change` follows any gamepad that connects while none is followed. On the Linux machine `gilrs` 0.11.2 lists the Keychron K10's "System Control" interface first, so the client follows it and ignores the controller.
- Evidence: a probe built against `gilrs` 0.11.2 listed the keyboard interface as gamepad 0 and the controller as gamepad 1. The keyboard interface has no South button, no Start button and no stick axes; the controller has all of them. The session log showed `gamepad connected gamepad=Keychron Keychron K10 Version 2 System Control`. Unplugging the keyboard made the controller work, before and during a session.
- Decision: the owner decided on 2026-12-10 that, without a setting, the client follows the first connected device that has the A button, the Start button and both sticks ([Features](../docs/features.md#gamepad-input-and-rumble)).

## Scope

In scope:

- Which device `Gamepads` follows when no input device is set: at start, when a device connects while none is followed, and when the followed device disconnects.
- A log line that names the followed device each time it changes.

Out of scope:

- The `input_device` setting, `--input-device` and `seriousx controllers`, which are T109.
- The guide button (B4) and any change to how a followed device's state is read.

## Units of work

1. **Regression test.** In `crates/input/src/gamepads.rs`, add a trait `Controls` with `has_button(Pad) -> bool` and `has_axis(Axis) -> bool`, implemented for `gilrs::Gamepad` from `button_code` and `axis_code`. Add `is_controller(&impl Controls) -> bool`, true when the device has South, Start, `LeftStickX`, `LeftStickY`, `RightStickX` and `RightStickY`. Add `first_controller<K, D: Controls>(devices: impl IntoIterator<Item = (K, D)>) -> Option<K>`, written first with the present behaviour: the first device listed. Add tests with made devices: `a_keyboards_control_keys_are_not_a_controller` (the buttons and axes the probe found on the keyboard interface: East only), `an_xbox_controller_is_a_controller`, and `the_first_controller_is_followed_and_not_the_first_device` (keyboard interface listed before the controller). Done when the third test fails with the present behaviour, and the first two pass.
2. **Fix.** Make `first_controller` return the key of the first device for which `is_controller` is true. Use it in `Gamepads::new`; in `next_change` on `Connected`, follow the device only when none is followed and it is a controller; on `Disconnected` of the followed device, follow the first other connected controller. Log `gamepad followed` with the device's name each time the followed device changes, including at start. Done when every test of the workspace passes, and `cargo fmt --all --check` and `cargo clippy --workspace --all-targets --locked -- -D warnings` pass.
3. **Owner check.** On the Linux machine, the owner starts `seriousx play` with the keyboard plugged in, and the controller drives the console. Done when the owner reports it.

## Done when

- `the_first_controller_is_followed_and_not_the_first_device` failed before the fix and passes after it.
- The workspace checks pass.
- The owner's controller works on Linux with the keyboard plugged in.
- The bug entry is `fixed`, with its spec and summary linked.
