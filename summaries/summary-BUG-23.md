# BUG-23: The native Linux reader ignores dropped events, so a release can be lost

## Spec

[spec-BUG-23](../specs/spec-BUG-23.md)

## Work carried out

- `crates/controllers-native/src/linux.rs`: `Controls::apply` gives `Applied::Nothing`, `Changed` or `ReadAgain`. `SYN_DROPPED` starts a recovery in which events are ignored; the next `SYN_REPORT` ends it with `ReadAgain`, and `Device::read` then reads the whole state with `Device::read_state` (`EVIOCGKEY` and `EVIOCGABS` for each axis and hat, through B24's `Controls::set_state`), giving the reading if it changed. The behaviour is SDL's.
- Test: a press and its report apply; after `SYN_DROPPED` a button event is ignored and the report asks for the state; events then apply as before.

## Deviations from the spec

- The event handling had already moved into `Controls` with B24, as B24's summary says.

## Verification

- `cargo fmt --all --check` and `cargo clippy --workspace --all-targets --locked -- -D warnings` pass.
- `cargo test --workspace --locked`: 700 passed, 0 failed, 8 ignored.
- Not checked on a controller: an overflow of the kernel's buffer cannot be brought about on demand.
