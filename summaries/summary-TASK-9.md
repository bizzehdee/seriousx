# T9: Xbox token chain

## Spec

[spec-TASK-9](../specs/spec-TASK-9.md)

## Work carried out

1. **Endpoints by service.** `Endpoints` holds a base URL for `MicrosoftLogin`, `XboxUserAuth` and `XboxXsts`. `with_base_url(service, base_url)` replaces `with_microsoft_login`; the T8 code and tests use the new names. Four tests.
2. **Timestamp parser.** `crates/auth/src/timestamp.rs`. Two tests: six known times, twelve rejected forms.
3. **Xbox tokens.** `crates/auth/src/xbox.rs`: `XboxToken`, `RelyingParty`, `request_xbox_user_token`, `request_xsts_token`. Five tests in `crates/auth/tests/xbox_tokens.rs`.
4. **NOTICE.** Entry 2.

## Deviations from the spec

- The parser test rejects four forms the spec did not list: a fraction with no digit, a comma as the fraction mark, a space in place of `T`, and a sign in the year.

## Verification

Run on Windows with cargo 1.100.1:

| Command | Observed result |
|---|---|
| `cargo fmt --all --check` | exit 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | exit 0 |
| `cargo build --workspace --all-targets --locked` | exit 0 |
| `cargo test --workspace --locked` | exit 0, 35 tests passed (8 in `seriousx-app`; in `seriousx-auth` 15 unit tests, 7 device code tests and 5 Xbox token tests) |

Every test request goes to a `wiremock` server on a loopback address. The tests use made-up values.

Unverified:

- Both requests against the Xbox services. Task T12 does that with the owner.
- The form of `NotAfter` that the services send. The parser accepts the form of the reference's type definitions and rejects every other form, so a different form fails with `InvalidField` for `NotAfter` and does not give a wrong expiry.
- Which of the ported headers the services require. The XSTS request sends the reference's browser `User-Agent` string.

## Follow-up

- T12: with the owner, test whether the XSTS request works without the browser `User-Agent`, `Origin` and `Referer` headers.
