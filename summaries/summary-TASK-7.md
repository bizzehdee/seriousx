# T7: Configuration that supplies the client ID

## Spec

[spec-TASK-7](../specs/spec-TASK-7.md)

## Work carried out

1. **`ClientId`.** Added `crates/auth/src/client_id.rs` with `ClientId` and `InvalidClientId`, exported from the crate. Three tests in the same file.
2. **Configuration directory.** Added `crates/app/src/config_dir.rs`. Six tests in the same file: three compiled on Windows, four compiled on other systems (one is shared).
3. **Configuration file.** Added `crates/app/src/lib.rs` and `crates/app/src/config.rs` with `Config`, `ConfigError`, `default_path` and `load`. Five tests in the same file. `Cargo.toml` gains `toml` 1.2.3 (features `std`, `serde`, `parse`) and the workspace dependency `seriousx-auth`.
4. **Plan.** Updated the client ID row of `docs/data.md`.

## Deviations from the spec

- Unit 3 has one test that the spec did not list: the default path ends with `seriousx/seriousx.toml`.

## Verification

Run on Windows with cargo 1.100.1:

| Command | Observed result |
|---|---|
| `cargo fmt --all --check` | exit 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | exit 0 |
| `cargo build --workspace --all-targets --locked` | exit 0 |
| `cargo test --workspace --locked` | exit 0, 15 tests passed (8 in `seriousx-app`, 7 in `seriousx-auth`) |

Unverified: the three Linux tests of the configuration directory. They are not compiled on Windows, and the automated build has not run.

No file added by the task holds a client ID value. The tests use made-up values.

## Follow-up

None.
