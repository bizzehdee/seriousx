# T16: MSAL token request

## Spec

[spec-TASK-16](../specs/spec-TASK-16.md)

## Work carried out

1. **Service.** `Service::MicrosoftLive` and its production base URL in `Endpoints`.
2. **MSAL token.** `crates/auth/src/msal.rs`: `MsalToken` and `request_msal_token`. Three tests in `crates/auth/tests/msal_token.rs`.
3. **NOTICE.** Entry 4.

## Deviations from the spec

- The tests have a third case that the spec folded into the second: an answer with a field of the wrong type gives `InvalidResponse` and shows no token.

## Verification

Run on Windows with cargo 1.100.1:

| Command | Observed result |
|---|---|
| `cargo fmt --all --check` | exit 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | exit 0 |
| `cargo build --workspace --all-targets --locked` | exit 0 |
| `cargo test --workspace --locked` | exit 0, 56 tests passed (17 in `seriousx-app`, 39 in `seriousx-auth`) |

Every test request goes to a `wiremock` server on a loopback address. The tests use made-up values.

Unverified:

- The request against `login.live.com`: whether the service accepts the reference client ID with a refresh token from the device code flow, and whether it accepts the percent-encoded scope. No live request was sent.
- The lifetime of the token. The response is not read for one; the plan states "within 15 minutes" from the owner's handover.
- Whether the service replaces the refresh token. The client ignores the `refresh_token` field of the response, as the reference does.

## Follow-up

- A live check of this request needs the owner. It can be part of the acceptance run (T21).
