# T19: Later start

## Source

- Phase document: [Phase 2](../tasks/task_phase_2.md).
- Design: "Later start" in [Authentication](../docs/authentication.md).
- Follow-up of [T17](../summaries/summary-TASK-17.md): the `sign-in` subcommand moves to `TokenManager`.

## Scope

In scope:

- `TokenManager::restore`: load the stored refresh token and refresh silently.
- The `sign-in` subcommand uses `TokenManager` with the `KeyringStore`. It tries the stored sign-in first, and asks for a device code only when there is none or it no longer works. A sign-in is now stored.

Out of scope:

- Sign-out (T20). The file store and the choice between the two stores (T15); until then the subcommand fails on a system with no credential store.
- The acceptance run on the owner's machine (T21).

## Design

- `restore` returns `true` when the user is signed in, and `false` when no refresh token is stored.
- **Rejected refresh.** The stored token is deleted, the state is `SignedOut`, and `restore` returns `RefreshRejected` (the handling of T17).
- **Any other failure**, such as no network or a store that cannot be read: the state is `SignedOut`, the stored token stays, and `restore` returns the error. The next start tries the stored token again. A sign-in must not be lost because the machine was offline at start.
- `restore` on a manager that is signed in changes nothing and returns `true`.
- The chain after the refresh runs on the first token call, as in T17.
- **Output of the subcommand.** It prints the expiry of the web token and of the streaming token, the two tokens that `TokenManager` gives to callers. The three other expiry lines go: the manager does not show its inner tokens. A second line says whether the stored sign-in was used. No line prints a token.

## Units of work

1. **`restore`.** Tests in `crates/auth/tests/restore.rs`, with the support module of T17:
   - An empty store gives `false`, `SignedOut` and no request.
   - A stored token gives `true` and `SignedIn`; the refresh request holds the stored token; the store then holds the token of the answer; a streaming token call needs no device code.
   - A rejected refresh gives `RefreshRejected`, `SignedOut` and an empty store.
   - An HTTP 503 answer gives `UnexpectedStatus` and `SignedOut`; the store still holds the token; a token call gives `NotSignedIn`.
   - A store that cannot be read gives `Store`.
   - On a signed-in manager, `restore` gives `true` and sends no request.

2. **Subcommand.** `sign_in` in `crates/app` takes a `TokenManager`. `run_sign_in` builds it with `KeyringStore::open()`. Tests in `crates/app/tests/sign_in.rs`, with a store in memory:
   - First run: the code is printed, the two expiry times and the regions are printed, the store holds the refresh token, and no token is in the output.
   - Second run with the stored token: no device code request is sent, and the output says that the stored sign-in was used.
   - A stored sign-in that no longer works: the output says so, and the device code sign-in follows.
   - A declined sign-in stops after the code was printed (the existing test).

3. **Documents.** [Authentication](../docs/authentication.md): the later start, and the wording of rule 3 about what `SignedOut` means. [Features](../docs/features.md): the subcommand stores the sign-in.

## Done when

- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --workspace --all-targets --locked` and `cargo test --workspace --locked` each exit 0 on Windows.
- Every test of units 1 and 2 passes, and the earlier tests still pass.
