# T19: Later start

## Spec

[spec-TASK-19](../specs/spec-TASK-19.md)

## Work carried out

1. **`restore`.** `TokenManager::restore` in `crates/auth/src/token_manager.rs`. Six tests in `crates/auth/tests/restore.rs`. The in-memory store of the tests can now fail a load.
2. **Subcommand.** `sign_in` in `crates/app/src/sign_in.rs` takes a `TokenManager`; `run_sign_in` builds it with `KeyringStore::open()`. `CliError::Store` is new. Four tests in `crates/app/tests/sign_in.rs`, with a store in memory.
3. **Documents.** [Authentication](../docs/authentication.md): the later start and rule 3. [Features](../docs/features.md): the subcommand.

## Deviations from the spec

None.

## Verification

Run on Windows with cargo 1.100.1:

| Command | Observed result |
|---|---|
| `cargo fmt --all --check` | exit 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | exit 0 |
| `cargo build --workspace --all-targets --locked` | exit 0 |
| `cargo test --workspace --locked` | exit 0, 82 tests passed (19 in `seriousx-app`, 63 in `seriousx-auth`) |
| `seriousx sign-in --config ./no-such-file.toml` | exit 1, with the path and the two configuration lines |
| `seriousx sign-in --help` | exit 0, with the new description |

The first run of `cargo test` failed in one keyring test of T14, which this task did not change. It is recorded as bug B1. The run in the table is the second one.

Unverified:

- The subcommand with the real credential store and the real services. That is the acceptance run, T21, which needs the owner.
- The subcommand on Linux. Without a Secret Service it fails until T15 adds the file store.
- The streaming token expiry that the subcommand prints is right only for a token requested in the same run, which is always the case in the subcommand. `StreamingToken` holds a lifetime, not an expiry time, so another caller of a held token cannot tell when it expires.

## Follow-up

- B1: the intermittent keyring test failure.
- `StreamingToken` should carry its expiry time. No caller needs it yet; the session start (phase 3) is the first that may.
