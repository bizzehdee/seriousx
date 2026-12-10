# T17: `TokenManager`

## Spec

[spec-TASK-17](../specs/spec-TASK-17.md)

## Work carried out

1. **Refresh request.** `crates/auth/src/refresh.rs`: `refresh_microsoft_tokens`. The device code module shares its token response type, scope and error-code check with it. Three tests in `crates/auth/tests/refresh.rs`.
2. **Errors.** `AuthError::NotSignedIn`, `RefreshRejected` and `Store`.
3. **`TokenManager`.** `crates/auth/src/token_manager.rs`, with the `Clock` type. `XboxToken` and `StreamingToken` are `Clone`. Ten tests in `crates/auth/tests/token_manager.rs`; the server, the in-memory store and the clock are in `crates/auth/tests/support/mod.rs`, for reuse by T18 to T20.
4. **NOTICE.** Entry 5.

`crates/auth/Cargo.toml` takes `tokio` with the `sync` feature.

Also added: a learning about the `wiremock` header matcher.

## Deviations from the spec

- A failed device code request sets the state to `Failed`. The spec named `Failed` for a failed completion only.
- The refresh test has a case the spec did not list: HTTP 503 is not a rejection.
- The manager saves the refresh token after a refresh only when it differs from the one it sent. The spec said "after each refresh".

## Verification

Run on Windows with cargo 1.100.1:

| Command | Observed result |
|---|---|
| `cargo fmt --all --check` | exit 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | exit 0 |
| `cargo build --workspace --all-targets --locked` | exit 0 |
| `cargo test --workspace --locked` | exit 0, 69 tests passed (17 in `seriousx-app`, 52 in `seriousx-auth`) |

One test failed on the first run: the refresh test's mock did not match. Candidates were the `Cache-Control` matcher, the scope encoding and the other three fields. The scope encoding and the fields are matched the same way in tests that pass. The source of `wiremock` shows that `header` splits the request value on commas, so a value with commas cannot match. The test now uses `headers`; the request code did not change.

Every test request goes to a `wiremock` server on a loopback address. The tests use made-up values and a clock the test moves.

Unverified:

- The refresh request against Microsoft. No live refresh was sent.
- Whether Microsoft returns a different refresh token on each refresh, and whether the earlier one keeps working.
- Store calls from inside the async runtime on Linux. The Secret Service store blocks on D-Bus; nothing ran on Linux.

## Follow-up

- T19 moves the `sign-in` subcommand to `TokenManager`.
