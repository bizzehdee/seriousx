# T14: `CredentialStore` and the operating system's credential store

## Spec

[spec-TASK-14](../specs/spec-TASK-14.md)

## Work carried out

1. **Trait and error.** `crates/auth/src/credential_store.rs`: `CredentialStore` and `StoreError`.
2. **`KeyringStore`.** `crates/auth/src/keyring_store.rs`. Four tests in the same file; two of them are compiled on Windows only.
3. **Plan.** `docs/stack.md`, `docs/data.md` and `docs/authentication.md` name `keyring-core` and the "Local" persistence.

`Cargo.toml` pins `keyring-core` 1.1.0, `windows-native-keyring-store` 1.1.0 and `zbus-secret-service-keyring-store` 1.0.1 (`crypto-rust`). `Cargo.lock` now lists 282 packages; most of the 75 new ones are the D-Bus stack, which is built on Linux only.

Checked before adding (2026-12-10): each crate is MIT OR Apache-2.0 and comes from the `open-source-cooperative` organisation; `keyring` 4.2.0, which wraps the same three, was released on 2026-08-29; OSV lists no advisory for the three crates, `secret-service` 5.2.0 or `zbus` 5.19.0. OSV lists one informational notice in the Linux tree: RUSTSEC-2026-0370, `zvariant` is unmaintained because it was merged into `zbus` 6.

## Deviations from the spec

None.

Against the plan documents: the stack named the `keyring` crate. The owner approved it first, then chose `keyring-core` with the store crates when the check showed that `keyring` stores a Windows credential with "Enterprise" persistence and offers no way to change it.

## Verification

Run on Windows with cargo 1.100.1:

| Command | Observed result |
|---|---|
| `cargo fmt --all --check` | exit 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | exit 0 |
| `cargo build --workspace --all-targets --locked` | exit 0 |
| `cargo test --workspace --locked` | exit 0, 53 tests passed (17 in `seriousx-app`, 36 in `seriousx-auth`) |
| `cmdkey /list`, filtered for the test credential name | no test credential left |

Correction, 2026-12-10: this check was not valid. Git Bash rewrote `/list` to a file path, so `cmdkey` listed nothing. See [T21](summary-TASK-21.md).

The four store tests ran against the real Windows Credential Manager, under a credential name that holds the process ID.

Unverified:

- The Linux path: the build of the D-Bus stack, and `KeyringStore` against a Secret Service. Nothing in this task ran on Linux.
- The length of a real refresh token. Windows accepts 2560 bytes. A longer token gives `StoreError::TooLong`; the acceptance run (T21) will show whether that happens.
- Whether `keyring-core` or the store crates copy the token in memory without erasing it. The Windows store erases its own copies; the client's `Secret` does not.

## Follow-up

- T15 chooses between `KeyringStore` and the file store.
