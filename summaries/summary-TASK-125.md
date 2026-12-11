# T125: Read the settings files with toml_edit

## Spec

[spec-TASK-125](../specs/spec-TASK-125.md)

## Work carried out

1. **Change.** `toml_edit`'s `serde` feature is on, and the five `toml::from_str` calls are `toml_edit::de::from_str`; `ConfigError::Invalid` keeps `toml_edit::de::Error` as its source. `toml` left the workspace's pins, the app's dependencies and `Cargo.lock`, where `cargo update --workspace` removed it and nothing else.
2. **Documents.** The Configuration file row of `docs/stack.md`.

## Deviations from the spec

None.

## Verification

- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --workspace --all-targets --locked` and `cargo test --workspace --locked` pass on Windows: 575 tests passed, none failed, with every test of the settings files unchanged.
- `Cargo.lock` no longer has a `toml` package.
- Linux: run with T126 and T127, in T127's summary.

## Not verified

- The text of a parse error in a hand-edited file, which is now `toml_edit`'s; no test reads that text.

## Follow-up

None.
