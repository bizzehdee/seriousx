# T18: HTTP 401 handling

## Spec

[spec-TASK-18](../specs/spec-TASK-18.md)

## Work carried out

1. **Shared sign-out step.** `TokenManager::forget_sign_in` drops every token, deletes the stored refresh token and sets `SignedOut`. The rejected refresh of T17 uses it.
2. **The two methods.** `crates/auth/src/token_manager/retry.rs`: `CallOutcome`, `call_with_web_token` and `call_with_streaming_token`. `AuthError::Unauthorized` is new. Five tests in `crates/auth/tests/unauthorized.rs`.

[Authentication](../docs/authentication.md) rule 3 now says that the stored refresh token is deleted after the second HTTP 401.

## Deviations from the spec

None.

## Decision for the owner to confirm

Rule 3 said only "set `AuthState` to `SignedOut`". This task also deletes the stored refresh token at that point. The other choice keeps it: the next start would then sign in silently again, and a service fault that answers HTTP 401 twice would not force a new sign-in. Deletion was chosen because a credential that a service has rejected twice should not stay stored.

## Verification

Run on Windows with cargo 1.100.1:

| Command | Observed result |
|---|---|
| `cargo fmt --all --check` | exit 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | exit 0 |
| `cargo build --workspace --all-targets --locked` | exit 0 |
| `cargo test --workspace --locked` | exit 0, 74 tests passed (17 in `seriousx-app`, 57 in `seriousx-auth`) |

Unverified:

- Whether the xHome and Xbox web services answer HTTP 401 for an expired or revoked token. No caller exists yet; the console list (phase 3) is the first.
- Two callers rejected at the same time. The code reuses the first caller's refresh; no test runs two calls concurrently.
