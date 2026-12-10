# B3: The controller gives no input on Linux when a keyboard also reports itself as a joystick

## Spec

[spec-BUG-3](../specs/spec-BUG-3.md)

## Work carried out

1. **Regression test.** Added the trait `Controls`, implemented for `gilrs::Gamepad`, and `is_controller` and `first_controller` to `crates/input/src/gamepads.rs`, with `first_controller` returning the first device listed, as before. Added `a_keyboards_control_keys_are_not_a_controller`, `an_xbox_controller_is_a_controller` and `the_first_controller_is_followed_and_not_the_first_device`. The third failed with `left: Some(0)`, `right: Some(1)`: the keyboard interface was chosen. The first two passed.
2. **Fix.** `first_controller` returns the first device that `is_controller` accepts. `Gamepads::new` follows it; `next_change` follows a device that connects only when none is followed and it is a controller, and after the followed device disconnects follows the first other connected controller. A new method `follow` logs `gamepad followed` with the device's name, or `no gamepad followed`, each time the followed device changes, including at start. It replaces the log line `gamepad connected`.
3. **Owner check.** The owner ran `seriousx play` on the Linux machine with the keyboard plugged in, and the controller worked without the workaround. The log showed `gamepad followed gamepad=Generic X-Box pad`.

## Deviations from the spec

- The spec did not say that the log line `gamepad connected` goes. It is replaced by `gamepad followed`, which also covers the follow at start and after a disconnect.
- `docs/features.md`: the status of Gamepad input and rumble no longer says that T109 is to fix B3. The spec did not list this change.

## Verification

- `cargo test -p seriousx-input --lib --locked` before the fix: 17 passed, 1 failed (`the_first_controller_is_followed_and_not_the_first_device`). After the fix: 18 passed.
- `cargo fmt --all --check` and `cargo clippy --workspace --all-targets --locked -- -D warnings`: exit 0.
- `cargo test --workspace --locked`: 390 passed, 0 failed, 4 ignored.
- The owner's run on Linux, reported above. Not checked on Windows: there the gamepads that `gilrs` lists come from Windows.Gaming.Input, and whether each has a mapped South, Start and both sticks was not tested.

## Follow-up

None.
