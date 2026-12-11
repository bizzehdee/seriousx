# T125: Read the settings files with toml_edit

## Source

- Phase document: [Phase 10](../tasks/task_phase_10.md). The owner's decision in T106 ([record](../docs/decisions/t106-crate-review.md)): read `seriousx.toml` and the window-mode state file with `toml_edit`'s reader in place of `toml`.

## Behaviour

- The five reads that use `toml::from_str` (in `config.rs`, `config_edit.rs`, `window_mode.rs`, and a test in `cli.rs`) use `toml_edit::de::from_str`, with `toml_edit`'s `serde` feature on. `ConfigError::Invalid` keeps `toml_edit::de::Error` as its source.
- `toml` leaves the workspace's pins and the app's dependencies, and `Cargo.lock`.
- Every setting reads as before. The text of a parse error is `toml_edit`'s, which T106 says is the same parser.

## Units of work

1. **Change.** Make the change. Done when the workspace checks pass on Windows and Linux, with every existing test of the settings files unchanged and passing, and `cargo tree` no longer lists `toml`.
2. **Documents.** `docs/stack.md`, if it names `toml`.

## Done when

- The checks pass on both systems, and `toml` is gone from `Cargo.lock`.
