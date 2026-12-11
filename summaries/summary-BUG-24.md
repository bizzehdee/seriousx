# BUG-24: The native Linux reader does not read buttons and the d-pad when a controller connects

## Spec

[spec-BUG-24](../specs/spec-BUG-24.md)

## Work carried out

- `crates/controllers-native/src/linux.rs`: a new `Controls` part holds a device's layout, ranges, raw state, mapping and last reading, with no file. `Controls::set_state` sets every button from a key bitmap and every hat and axis from its value; `Controls::apply` takes over the handling of one event from `Device`. `Device::open` reads the keys held down with `EVIOCGKEY` (`keys_down`, through a shared `bitmap` with `EVIOCGBIT`) and gives them, with the axis and hat values it already reads, to `set_state`.
- Tests: the state read in full sets a held button, a hat's direction, a trigger and a stick, gives no change when read again, and clears a released button; the `EVIOCGKEY` request number.

## Deviations from the spec

- The event handling moved out of `Device` into `Controls` here, not in B23 as B23's spec put it, because the reading of the whole state needs the same part. B23 builds on it.

## Verification

- `cargo fmt --all --check` and `cargo clippy --workspace --all-targets --locked -- -D warnings` pass.
- `cargo test --workspace --locked`: 699 passed, 0 failed, 8 ignored.
- Not yet checked on a controller: the owner's run of T149 covers it.
