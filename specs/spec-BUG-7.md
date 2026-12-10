# B7: The controller's triggers do nothing

## Source

- Bug: [B7](../tasks/bugs.md#b7-the-controllers-triggers-do-nothing).
- Features served: [Gamepad input and rumble](../docs/features.md#gamepad-input-and-rumble).

## Diagnosis

Candidate 1 is confirmed. A probe built outside the repository showed that `gilrs` 0.11.2 maps the owner's "Generic X-Box pad" with its own driver mapping (`MappingSource::Driver`), not an SDL mapping: the pad has no `LeftTrigger2` or `RightTrigger2` button, and has the axes `LeftZ` and `RightZ`, which `gilrs`'s fallback mapping gives to `ABS_Z` and `ABS_RZ`, where the Linux `xpad` driver reports the triggers. `state_of` reads only the buttons, so both triggers are always 0. Candidates 2 and 3 do not apply to this pad; candidate 4 cannot explain a trigger that reads 0 when fully pressed.

From `gilrs`'s source: an axis's raw range is mapped to -1 to 1 (`axis_value`), so a released trigger is about -1 and a full one 1. An axis has no value until its first event (`State::value` gives 0.0 "when there is no information"), and a trigger at rest sends none, so `value` would read a released trigger as half pressed before it is first touched.

## Fix

1. `Reading::amount` gives `None` when the pad has no such button. A new `Reading::known_axis` gives an axis's value only once the axis has reported one.
2. `state_of` reads each trigger from its button when the pad has one, and otherwise from `LeftZ` or `RightZ` as `(value + 1) / 2`, with no value read as 0. An amount below 0.01 reads as 0: with `xpad`'s range of 0 to 255, `gilrs` reads a released trigger as -0.992, 1/256 short of -1.
3. Regression tests in `crates/input/src/gamepads.rs`: triggers read from the axes when the pad has no trigger buttons; a trigger axis with no value yet reads 0; a released trigger axis reads 0; the buttons are still used when the pad has them.

## Done when

- The tests above pass, and `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo test --workspace --locked` pass.
- The owner reports that both triggers work in a game, by degrees, and that an untouched trigger does nothing.
