# T20: Sign-out

## Source

- Phase document: [Phase 2](../tasks/task_phase_2.md).
- Design: rule 4 of [Authentication](../docs/authentication.md#rules): "Sign out" deletes the stored refresh token.
- Feature: [Sign-in and sign-out](../docs/features.md#sign-in-and-sign-out).

## Scope

In scope:

- `TokenManager::sign_out`.
- A `sign-out` subcommand of the `seriousx` binary. The phase document names sign-out in `auth` only. The subcommand is added because T19 made `sign-in` store the sign-in, and the sign-out control of the user interface is in phase 8: until then the user would have no way in the application to delete what it stored. The owner can reject the subcommand; `TokenManager::sign_out` does not depend on it.

Out of scope:

- Revoking the refresh token at Microsoft. The reference has no such request, and none is ported. After a sign-out, a copy of the refresh token would still work until Microsoft expires it. No copy exists outside the credential store.
- The sign-out control of the user interface (T82).

## Design

- `sign_out` drops every token in memory, sets `SignedOut` and deletes the stored refresh token. When the deletion fails it returns the store error, so that a user interface can say that the sign-in is still stored. The tokens in memory are dropped and the state is `SignedOut` in both cases.
- `sign_out` on a manager that is signed out succeeds: deleting nothing is not an error.
- The subcommand needs no configuration file and no network: it deletes the stored refresh token through the `CredentialStore` and prints one line. It must work when the configuration is missing or broken.

## Units of work

1. **`TokenManager::sign_out`.** The shared step of T18 (`forget_sign_in`) is split: one function drops, sets the state and returns the deletion result; `sign_out` returns that result, and the two rejection paths log it. Tests in `crates/auth/tests/sign_out.rs`, with the support module:
   - After a sign-in, `sign_out` gives `SignedOut` and an empty store; a token call gives `NotSignedIn`; no refresh request is sent; `restore` gives `false`.
   - `sign_out` on a signed-out manager succeeds.
   - A store that cannot delete gives `Store`; the state is `SignedOut` and a token call gives `NotSignedIn`.

2. **Subcommand.** `crates/app/src/sign_out.rs` with `sign_out(store, out)`, and `Command::SignOut` in the command line. Unit tests with a store in memory: the store's `delete` is called and the line is printed; a failed deletion is an error and prints nothing.

3. **Documents.** [Features](../docs/features.md): the subcommand. [Authentication](../docs/authentication.md): rule 4 names that the token is not revoked at Microsoft.

## Done when

- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --workspace --all-targets --locked` and `cargo test --workspace --locked` each exit 0 on Windows.
- Every test of units 1 and 2 passes, and the earlier tests still pass.
- `seriousx sign-out` exits 0 on this machine, where no sign-in is stored.
