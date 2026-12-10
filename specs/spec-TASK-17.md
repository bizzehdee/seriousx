# T17: `TokenManager`

## Source

- Phase document: [Phase 2](../tasks/task_phase_2.md).
- Design: [Authentication](../docs/authentication.md): the token table, the structure of the `auth` crate, and rules 1 and 2.
- Request 3 (refresh) of [the xal-node extract](../research/extracts/xal-node-sign-in-requests.md), checked against the archived `src/msal.ts` (`refreshUserToken`, `getOrRefreshUserToken`).
- Lifetimes seen in [the first live sign-in](../docs/decisions/a1-first-sign-in.md).

## Scope

In scope:

- The refresh request, ported from `xal-node`, with its `NOTICE` entry.
- `TokenManager` in the `auth` crate: it holds the tokens in memory, returns a valid web token, streaming token or MSAL token, and requests a new one when the held one is about to expire.
- The sign-in through the manager, so that it has a refresh token: start (device code) and completion (poll). The manager sets `AuthState` to `AwaitingUser`, `SignedIn` or `Failed`.
- Saving the refresh token to the `CredentialStore` after sign-in and after each refresh.
- `tokio` 1.54.1 with the `sync` feature as a dependency of `auth`, for a lock that is held across a request. The owner approved `tokio`.

Out of scope:

- HTTP 401 handling for callers (T18).
- Loading the stored refresh token at start (T19). Sign-out (T20).
- A change of the `sign-in` subcommand. It keeps using `AuthClient` until T19.
- Notification of state changes. A user interface reads `state()`; no current task needs a subscription.

## Design

- **One lock.** All tokens are behind one async lock, held while a token is requested. Two callers that need the same expired token cause one request, not two.
- **Margin.** A token counts as expired 60 seconds before its expiry time, as in the reference.
- **Chain.** A token is requested from the token before it in the chain, and each link is reused while it is valid: refresh token, Microsoft access token, Xbox user token, XSTS token (web or streaming), streaming token.
- **MSAL token.** Never held. Each call requests a new one, because it is short-lived and used once per session start.
- **Refresh token rotation.** A refresh returns a refresh token. The manager keeps it and saves it to the store. When the save fails after a refresh, the manager logs a warning and continues: the session works, and only the next start is affected. When the save fails after a sign-in, the sign-in fails, because the user expects to stay signed in.
- **Rejected refresh.** HTTP 400 on a refresh means the refresh token no longer works. The manager drops every token, deletes the stored refresh token and sets `SignedOut`.
- **Clock.** The time source is a parameter, so that a test can move time.
- **Store calls are synchronous.** They are short local calls, made while the lock is held.

## Units of work

1. **Refresh request.** Add `crates/auth/src/refresh.rs` with `AuthClient::refresh_microsoft_tokens(refresh_token)`. Form POST to `/consumers/oauth2/v2.0/token` with `client_id`, `grant_type=refresh_token`, `refresh_token` and the sign-in scope, and the header `Cache-Control: no-store, must-revalidate, no-cache`. HTTP 400 gives the new `AuthError::RefreshRejected` with the OAuth error code when it is a plain code. Tests in `crates/auth/tests/refresh.rs`: the fields sent and the tokens returned; HTTP 400 gives `RefreshRejected` with the code; no token in the error text.

2. **Errors.** `AuthError` gains `NotSignedIn`, `RefreshRejected` and `Store` (from `StoreError`).

3. **`TokenManager`.** Add `crates/auth/src/token_manager.rs` with `TokenManager::new(client, store, clock)`, `state()`, `start_sign_in()`, `complete_sign_in(code, sleep)`, `web_token()`, `streaming_token()` and `msal_token()`. `XboxToken` and `StreamingToken` become `Clone`, because the manager keeps one copy and returns another.

   Tests in `crates/auth/tests/token_manager.rs`, against a local `wiremock` server with request counts, an in-memory store and a clock the test moves:
   - Before sign-in, each token call gives `NotSignedIn`, and the state is `SignedOut`.
   - Sign-in: the state is `AwaitingUser` after the start and `SignedIn` after completion, and the store holds the refresh token.
   - A declined sign-in sets `Failed`, and the store stays empty.
   - A sign-in whose save fails returns the store error and does not set `SignedIn`.
   - Two calls for the streaming token cause one request to each service.
   - After the streaming token's lifetime, a call requests a new streaming token and no other token.
   - Inside the last 60 seconds of a token's lifetime, a call requests a new one.
   - After the Microsoft access token and the Xbox tokens have expired, a call sends a refresh with the stored refresh token, and the store then holds the refresh token of the answer.
   - A rejected refresh gives `RefreshRejected`, sets `SignedOut` and empties the store.
   - Each call for the MSAL token sends a request with the current refresh token.

4. **NOTICE.** Add the entry for the refresh request.

## Done when

- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --workspace --all-targets --locked` and `cargo test --workspace --locked` each exit 0 on Windows.
- Every test of units 1 and 3 passes, and the earlier tests still pass.
