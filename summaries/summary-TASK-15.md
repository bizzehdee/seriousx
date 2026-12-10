# T15: File store for the refresh token

## Spec

[spec-TASK-15](../specs/spec-TASK-15.md)

## Work carried out

1. **`FileStore`.** `crates/auth/src/file_store.rs`, Unix only, and `StoreError::Insecure`. Ten unit tests.
2. **Data directory.** `user_data_dir` with three tests.
3. **Choice.** `crates/app/src/store.rs`: `open_store()`, `OpenedStore` and its notice. Six tests, four of them Unix only. `sign-in` and `sign-out` use `open_store()`, and `sign-in` prints the notice.
4. **Documents.** [Data](../docs/data.md), [Authentication](../docs/authentication.md), [Features](../docs/features.md).

Also added: a learning about running the Linux checks through WSL. The `reqwest` learning now says that the Linux build is verified.

## Deviations from the spec

- `user_data_dir` is in `crates/app/src/user_dirs.rs`, which is the renamed `config_dir.rs`. The spec named a new file `data_dir.rs`. The two functions share the rule for a relative value.
- The file store tests have one case the spec did not list: `delete` removes a left temporary file.

## Verification

The four checks are `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --workspace --all-targets --locked` and `cargo test --workspace --locked`, with cargo 1.100.1.

| System | Observed result |
|---|---|
| Windows 11 | Each check exit 0. 90 tests passed (24 in `seriousx-app`, 66 in `seriousx-auth`). |
| Linux (WSL Ubuntu 24.04) | Each check exit 0. 106 tests passed. |
| Linux, `seriousx sign-out` | exit 0, with no Secret Service on the system. No data directory was created. |

This was the first run of the workspace on Linux. Before this task's changes, the four checks passed there with 87 tests.

Unverified:

- A sign-in on Linux that writes the token file. It needs the owner.
- The Secret Service path of `KeyringStore`. WSL has none, so the keyring tests return early on Linux.
- A store call from inside the async runtime with a real Secret Service.
- Another Unix than Linux.
- The owner check for a privileged user. No test runs as root.

## Follow-up

None.
