# T18: HTTP 401 handling

## Source

- Phase document: [Phase 2](../tasks/task_phase_2.md).
- Design: rule 3 of [Authentication](../docs/authentication.md#rules): "On an HTTP 401 response, refresh one time and retry one time. If that fails, set `AuthState` to `SignedOut`."

## Scope

In scope:

- Two methods of `TokenManager` that run a caller's request with a token and apply rule 3: one for the web token, one for the streaming token.

Out of scope:

- The requests themselves. The callers are in later phases (console list, session start); they report "unauthorised" to the manager and do not handle it.
- HTTP 401 inside the token chain. A 401 from an Xbox token request stays an `UnexpectedStatus` error.
- The MSAL token. It is new on every call, so there is nothing to refresh.

## Design

- The caller passes a function that takes a token, performs its request and returns `CallOutcome::Done(value)` or `CallOutcome::Unauthorized`. The manager does not know the caller's request or error type.
- The token lock is not held while the caller's request runs.
- **Refresh one time.** After the first `Unauthorized`, the manager drops every held token except the refresh token, so that the next token comes from a new refresh. It drops them only when the rejected token is still the held one: when two callers are rejected at the same time, the second one reuses the first one's refresh.
- **Retry one time.** The function runs once more with the new token.
- **Then `SignedOut`.** After a second `Unauthorized`, the manager drops every token, deletes the stored refresh token, sets `SignedOut` and returns the new `AuthError::Unauthorized`. The stored token is deleted so that the state and the store agree: `SignedOut` means that no usable refresh token is stored.
- A rejected refresh between the two calls already sets `SignedOut` (T17), and its error is returned.

## Units of work

1. **Shared sign-out step.** Move "drop every token, delete the stored token, set `SignedOut`" of T17 into one function of `TokenManager`, used by the rejected refresh and by this task.

2. **The two methods.** Add `crates/auth/src/token_manager/retry.rs` with `CallOutcome`, `TokenManager::call_with_web_token` and `TokenManager::call_with_streaming_token`, and add `AuthError::Unauthorized`.

   Tests in `crates/auth/tests/unauthorized.rs`, with the support module of T17 and request counts:
   - A call that is accepted runs once, and no refresh is sent.
   - A call that is rejected once runs twice; one refresh is sent, each link of the chain is requested a second time, and the state stays `SignedIn`.
   - A call that is rejected twice runs twice and gives `Unauthorized`; the state is `SignedOut`, the store is empty, and a later token call gives `NotSignedIn`.
   - A call that is rejected once, followed by a rejected refresh, runs once and gives `RefreshRejected`; the state is `SignedOut`.
   - The web token method does the same as the streaming token method for "rejected once".

## Done when

- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --workspace --all-targets --locked` and `cargo test --workspace --locked` each exit 0 on Windows.
- Every test of unit 2 passes, and the earlier tests still pass.
