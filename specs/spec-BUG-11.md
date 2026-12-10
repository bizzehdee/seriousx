# B11: The Windows build fails in the settings file writer

## Source

- Bug: [B11](../tasks/bugs.md#b11-the-windows-build-fails-in-the-settings-file-writer).
- Features served: [Settings window](../docs/features.md#settings-window).

## Diagnosis

Read from the code, not built for Windows. T112's import of `key_bindings` in `crates/app/src/config_edit.rs` sits under `#[cfg(unix)]`, which was meant for the `std::os::unix` import below it.

## Fix

1. `crates/app/src/config_edit.rs`: the `cfg` attribute back on the `std::os::unix` import, and the `key_bindings` import with the crate's other imports.
2. No test: the workspace's checks run on Linux, where both versions build. The Windows build is checked when the owner next runs the checks there or CI runs.

## Done when

- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo test --workspace --locked` pass on Linux, and the imports read as above.
