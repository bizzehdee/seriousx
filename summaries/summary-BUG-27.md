# BUG-27: The native backend lists controllers by another name than it reports them

## Spec

[spec-BUG-27](../specs/spec-BUG-27.md)

## Work carried out

- `crates/controllers-native/src/linux.rs`: `Device` keeps the kernel's name (`EVIOCGNAME`), and `Reader::publish` lists each controller by it, the same name `Event::Connected` gives. The database line's name is no longer used for the list.

## Deviations from the spec

None.

## Verification

- `cargo fmt --all --check` and `cargo clippy --workspace --all-targets --locked -- -D warnings` pass.
- `cargo test --workspace --locked`: 700 passed, 0 failed, 8 ignored.
- No test added, as the spec says: the list is built in the reader thread from a device that needs a real file.
