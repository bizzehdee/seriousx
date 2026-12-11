# BUG-26: The native Linux reader numbers buttons and hats differently from SDL

## Spec

[spec-BUG-26](../specs/spec-BUG-26.md)

## Work carried out

- `crates/controllers-native/src/linux.rs`: `Layout::of` takes each axis's `EVIOCGABS` information (`AxisInfo`) and numbers as SDL at `d9b6d25f`: buttons from `BTN_JOYSTICK` to below `KEY_MAX`, then from 0, keyboard codes included; a hat only for a pair whose axes look digital (`is_digital_hat`, SDL's guess); axes below `ABS_MAX`, skipping only a digital hat's. `Device::open` reads each axis's information once and gives it to both the layout and the ranges.
- Tests: the `xpad` layout as before, now from its driver's real ranges; a key code (`KEY_RECORD`) numbered after the joystick buttons and `KEY_MAX` not numbered; an analog hat pair numbered as axes; the digital-hat guess.

## Deviations from the spec

None.

## Verification

- `cargo fmt --all --check` and `cargo clippy --workspace --all-targets --locked -- -D warnings` pass.
- `cargo test --workspace --locked`: 698 passed, 0 failed, 8 ignored.
- Not checked on a controller that reports a key code; the owner's pad reports none.
