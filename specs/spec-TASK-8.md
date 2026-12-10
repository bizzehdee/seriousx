# T8: Device code flow

## Source

- Phase document: [Phase 2](../tasks/task_phase_2.md).
- Features served: [Sign-in and sign-out](../docs/features.md#sign-in-and-sign-out). Design: [Authentication](../docs/authentication.md), first start, steps 2 to 5.
- Requests: 1 and 2 of [the xal-node extract](../research/extracts/xal-node-sign-in-requests.md). Error codes and polling rules: the Microsoft Learn page archived at `research/sources/ms-learn-device-code-flow-2026-12-10.md`.

## Scope

In scope:

- In the `auth` crate: the HTTP client with its limits, the endpoint set, the error type, `AuthState`, the device code request and the poll.
- The dependencies `reqwest` 0.13.5 (features `rustls`, `json`, `form`; no default features), `tracing` 0.1.44, and for tests `tokio` 1.54.1 and `wiremock` 0.6.5. The owner approved each one. Each is pinned exactly.
- The `NOTICE` entry for the two ported requests.

Out of scope:

- Refresh, the Xbox tokens, the streaming token and the MSAL token (T9, T10, T16, T19).
- Storage of the refresh token (T14, T15), and any transition to `SignedIn` or `Failed` (T17 to T20 own the state machine).
- The subcommand that shows the code to the user (T11).
- A retry after a transport failure. A failed request ends the poll with an error, and the user starts sign-in again.

## Differences from the reference, by design

The reference retries every second after any error, for 900 seconds. This task follows the Microsoft documentation and RFC 8628 instead: it waits `interval` seconds between polls, lengthens the interval by 5 seconds on `slow_down`, stops on `authorization_declined` and `expired_token`, and stops when the lifetime `expires_in` has passed.

## Units of work

1. **Dependencies.** Add the four crates to `[workspace.dependencies]` and to `crates/auth/Cargo.toml` (`reqwest`, `tracing` and `serde_json` as dependencies; `tokio` with `macros` and `rt-multi-thread`, and `wiremock`, as development dependencies). Done when the workspace builds with the regenerated `Cargo.lock`.

2. **Endpoints.** Add `crates/auth/src/endpoints.rs` with `Endpoints`. `Endpoints::production()` holds the Microsoft sign-in base URL `https://login.microsoftonline.com`. `with_microsoft_login(&str)` replaces it and rejects a URL that is not `https`, unless its host is a loopback address, which tests use. Tests: an `https` URL and an `http` loopback URL are accepted; an `http` URL on another host and a string that is not a URL are rejected.

3. **HTTP exchange and errors.** Add `crates/auth/src/error.rs` with `AuthError` and `Service`, and `crates/auth/src/http.rs` with the shared exchange. The client has a 10 second connect timeout and a 30 second request timeout and follows no redirect. A response body is read up to 1 MiB. No error holds a response body or a URL. A JSON decoding failure is reported by its category, line and column only. Tests, against a local `wiremock` server: a body of more than 1 MiB gives `ResponseTooLarge`; a redirect is not followed.

4. **`AuthState`.** Add `crates/auth/src/state.rs` with the four states of [Authentication](../docs/authentication.md#structure-of-the-auth-crate). `AwaitingUser` holds the URL, the code and the expiry as a `SystemTime`.

5. **Device code request and poll.** Add `crates/auth/src/client.rs` with `AuthClient` (client ID, endpoints, HTTP client) and `crates/auth/src/device_code.rs` with `DeviceCode`, `MicrosoftTokens`, `AuthClient::request_device_code` and `AuthClient::poll_device_code`.
   - The request validates the response: `user_code` is 1 to 64 printable ASCII characters, `verification_uri` is an `https` URL, `expires_in` is 1 to 1800 seconds, and `interval` is limited to 1 to 60 seconds (5 when absent).
   - `DeviceCode::awaiting_user(now)` returns `AuthState::AwaitingUser`.
   - The poll takes the sleep function as a parameter, so that tests do not wait. It returns `MicrosoftTokens` (access token and refresh token as `Secret`, and the lifetime), or `SignInDeclined`, `SignInExpired`, or `SignInRejected` with the server's error code when that code is 1 to 64 characters of lower-case letters, digits and underscores.
   - Log events, without any token or code: "device code issued" and "device code sign-in completed".

   Tests in `crates/auth/tests/device_code.rs`, against a local `wiremock` server, with made-up values:
   - The request sends the client ID and the scope, and returns the code, the URL and the `AwaitingUser` state.
   - Two `authorization_pending` answers then a success return the tokens after three waits of the interval.
   - `slow_down` lengthens the next wait by 5 seconds.
   - `authorization_declined` gives `SignInDeclined`; `expired_token` gives `SignInExpired`; another code gives `SignInRejected`.
   - With only `authorization_pending` answers, the poll stops with `SignInExpired` when the waits reach `expires_in`, after exactly `expires_in / interval` requests.
   - An HTTP 500 answer and an answer that is not JSON give errors whose `Display` and `Debug` text do not contain the response body.
   - A `user_code` with a control character, an `http` verification URL and `expires_in` of 0 are each rejected.

6. **NOTICE.** Add the entry for the device code request and poll: project `xal-node`, licence MIT, source file `src/msal.ts`.

## Done when

- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --workspace --all-targets --locked` and `cargo test --workspace --locked` each exit 0 on Windows.
- Every test of units 2, 3 and 5 passes.
- No test sends a request to a host other than the local `wiremock` server.
