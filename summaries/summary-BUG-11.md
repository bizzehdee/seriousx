# B11: The Windows build fails in the settings file writer

## Spec

[spec-BUG-11](../specs/spec-BUG-11.md)

## Work carried out

1. `crates/app/src/config_edit.rs`: `#[cfg(unix)]` is again on `use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};`, and `key_bindings` is imported with `config` in the `crate` imports.

## Deviations from the spec

None.

## Verification

- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo test --workspace --locked` pass on Linux.
- Not built for Windows at the time of the fix: no Windows target is installed on the owner's Linux machine, and the agent did not install one.
- Later, on 2026-12-11 on the owner's Windows machine at `1b3e7e6`: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --workspace --all-targets --locked` and `cargo test --workspace --locked` pass, 565 tests passed and none failed.

## Follow-up

None.
