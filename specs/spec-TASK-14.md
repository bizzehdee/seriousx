# T14: `CredentialStore` and the operating system's credential store

## Source

- Phase document: [Phase 2](../tasks/task_phase_2.md).
- Features served: [Sign-in and sign-out](../docs/features.md#sign-in-and-sign-out). Requirement R11 in [Constraints](../docs/constraints.md): the client stores only the refresh token, in the operating system's credential store.
- Design: [Authentication](../docs/authentication.md#structure-of-the-auth-crate).
- Owner decisions of 2026-12-10: use `keyring-core` with the store crates directly, not the `keyring` crate, so that the Windows credential can have "Local" persistence.

## Scope

In scope:

- The `CredentialStore` trait and its error type, in the `auth` crate.
- `KeyringStore`: the implementation on Windows Credential Manager and on the Linux Secret Service.
- The dependencies `keyring-core` 1.1.0, `windows-native-keyring-store` 1.1.0 (Windows only) and `zbus-secret-service-keyring-store` 1.0.1 with `crypto-rust` (Unix without macOS). Each is MIT OR Apache-2.0, and OSV listed no advisory for any of them on 2026-12-10. Each is pinned exactly.

Out of scope:

- The file store, and the choice between the two stores (T15).
- Any caller: `TokenManager` (T17), later start (T19), sign-out (T20).
- macOS. `KeyringStore::open` reports "not available" there.

## Decisions

- **Local persistence on Windows.** The store crate's default is "Enterprise", which copies the credential to other machines with a roaming profile. A refresh token must stay on the machine where the user signed in.
- **The value is stored as bytes, not as a password string.** The Windows store encodes a password string as UTF-16 and limits a credential to 2560 bytes, so a string may hold 1280 characters and bytes may hold 2560.
- **No error holds what the store returned.** Three error variants of `keyring-core` carry the stored bytes or the matching entries. The mapping drops them.

## Units of work

1. **Trait and error.** Add `crates/auth/src/credential_store.rs` with `CredentialStore` (`save`, `load`, `delete`) and `StoreError`. `load` returns "nothing stored" as a value, not as an error. `delete` succeeds when nothing is stored.

2. **`KeyringStore`.** Add `crates/auth/src/keyring_store.rs`. `KeyringStore::open()` connects to the platform store and reports `StoreError::Unavailable` when there is none. Tests in the same file, with a credential name that holds the process ID so that a test never touches a real credential, and that the test deletes:
   - Nothing stored loads as nothing. A saved token loads again. A second save replaces the first. After a delete nothing loads, and a second delete succeeds.
   - On Windows, the stored credential has "Local" persistence.
   - On Windows, a token of 2561 bytes gives `TooLong`, and the error text does not hold the token.
   - The error mapping drops the stored bytes: an error built from bytes does not show them in its `Display` or `Debug` text.
   - Where the platform has no store, `open` gives `Unavailable`. On Windows that outcome fails the test.

3. **Plan.** Update the credential storage rows of `docs/stack.md`, `docs/data.md` and `docs/authentication.md`.

## Done when

- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --workspace --all-targets --locked` and `cargo test --workspace --locked` each exit 0 on Windows.
- Every test of unit 2 passes on Windows against the real Credential Manager, and leaves no credential behind.
- The Linux path is proved when the Linux build and tests run. Until then it is unverified.
