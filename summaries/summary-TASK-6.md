# T6: A token type whose value cannot be printed

## Spec

[spec-TASK-6](../specs/spec-TASK-6.md)

## Work carried out

1. **Dependencies.** Added `[workspace.dependencies]` to `Cargo.toml` with `serde` 1.0.230, `serde_json` 1.0.157 and `thiserror` 2.0.21, each pinned exactly. `crates/auth/Cargo.toml` uses `serde` and `thiserror`, and `serde_json` for tests. `cargo` regenerated `Cargo.lock`.
2. **`Secret` type.** Added `crates/auth/src/secret.rs` with `Secret` and `EmptySecret`, exported from `crates/auth/src/lib.rs`. Added four tests in the same file.

## Deviations from the spec

None.

## Verification

Run on Windows with cargo 1.100.1:

| Command | Observed result |
|---|---|
| `cargo fmt --all --check` | exit 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | exit 0 |
| `cargo build --workspace --all-targets --locked` | exit 0 |
| `cargo test --workspace --locked` | exit 0, 4 tests passed in `seriousx-auth` |

Linux: unverified. The automated build has not run.

## Follow-up

None.
