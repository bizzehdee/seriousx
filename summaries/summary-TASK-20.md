# T20: Sign-out

## Spec

[spec-TASK-20](../specs/spec-TASK-20.md)

## Work carried out

1. **`TokenManager::sign_out`.** `drop_sign_in` drops the tokens, sets the state and returns the result of the deletion; `sign_out` returns it, and `forget_sign_in` logs it. Three tests in `crates/auth/tests/sign_out.rs`. The in-memory store of the tests can now fail a deletion.
2. **Subcommand.** `crates/app/src/sign_out.rs`, `Command::SignOut` and `CliError::SignOut`. Two unit tests of the function and one of the command line.
3. **Documents.** [Features](../docs/features.md) and rule 4 of [Authentication](../docs/authentication.md).

## Deviations from the spec

None.

## Decision for the owner to confirm

The `sign-out` subcommand is not in the phase document. It was added so that the application can delete the sign-in that `sign-in` stores, before the user interface exists (phase 8).

## Verification

Run on Windows with cargo 1.100.1:

| Command | Observed result |
|---|---|
| `cargo fmt --all --check` | exit 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | exit 0 |
| `cargo build --workspace --all-targets --locked` | exit 0 |
| `cargo test --workspace --locked` | exit 0, 88 tests passed (22 in `seriousx-app`, 66 in `seriousx-auth`) |
| `seriousx sign-out` | exit 0, "Signed out. No sign-in is stored. The next sign-in needs a code." |
| `seriousx --help` | exit 0, lists `sign-in` and `sign-out` |

`seriousx sign-out` ran against the real Windows Credential Manager, which held no SeriousX credential before or after.

Correction, 2026-12-10: "held no SeriousX credential" was not verified. The check used `cmdkey /list` from Git Bash, which rewrote `/list` to a file path, so `cmdkey` listed nothing. See [T21](summary-TASK-21.md).

Unverified:

- `seriousx sign-out` with a stored sign-in. That needs a real sign-in first (T21).
- Linux.

## Follow-up

None.
