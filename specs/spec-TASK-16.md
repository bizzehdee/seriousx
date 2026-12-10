# T16: MSAL token request

## Source

- Phase document: [Phase 2](../tasks/task_phase_2.md).
- Design: [Authentication](../docs/authentication.md), the MSAL token: it is sent to the streaming service to log in on the console, and is requested immediately before each session start.
- Request: 7 of [the xal-node extract](../research/extracts/xal-node-sign-in-requests.md), checked against the archived `src/msal.ts` (`getMsalToken`) and `src/lib/tokens/msaltoken.ts`.

## Scope

In scope:

- The request that exchanges the refresh token for an MSAL token, in the `auth` crate.
- The `login.live.com` service in `Endpoints` and `Service`, and the `NOTICE` entry.

Out of scope:

- The use of the token in a session start (phase 3), and the decision when to request it (T17).
- The `refresh_token` and `user_id` fields of the response. The reference does not store the returned refresh token, and no task reads the user ID, so the client keeps neither.
- A live request. The acceptance run (T21) or phase 3 does that with the owner.

## Difference from the reference

The reference builds the form body by hand and does not percent-encode the scope. This task sends the same four fields through the form encoder of `reqwest`, which encodes `:` and `/`. A form parser reads both as the same value.

## Units of work

1. **Service.** `Service` gains `MicrosoftLive`, and `Endpoints` its production base URL `https://login.live.com`. The test "every production base URL is https" covers it.

2. **MSAL token.** Add `crates/auth/src/msal.rs` with `MsalToken` (the token as a `Secret`) and `AuthClient::request_msal_token(refresh_token)`. The request is a form POST to `/oauth20_token.srf` with `client_id`, the scope `service::http://Passport.NET/purpose::PURPOSE_XBOX_CLOUD_CONSOLE_TRANSFER_TOKEN`, `grant_type=refresh_token` and `refresh_token`. The token is the `access_token` field of the response. Log event, without the token: "MSAL token issued".

   Tests in `crates/auth/tests/msal_token.rs`, against a local `wiremock` server, with made-up values:
   - The request sends the four fields, and returns the token.
   - HTTP 400 gives `UnexpectedStatus` with status 400 and the service.
   - The `Display` and `Debug` text of an error, and the `Debug` text of an `MsalToken`, do not contain a token.

3. **NOTICE.** Add the entry.

## Done when

- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --workspace --all-targets --locked` and `cargo test --workspace --locked` each exit 0 on Windows.
- Every test of unit 2 passes, and the earlier tests still pass.
