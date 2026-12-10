# T10: Streaming token exchange

## Spec

[spec-TASK-10](../specs/spec-TASK-10.md)

## Work carried out

1. **Service.** `Service::XhomeStreaming` and its production base URL in `Endpoints`.
2. **Streaming token.** `crates/auth/src/streaming.rs`: `StreamingToken`, `Region`, `default_region`, `request_streaming_token`. Five tests in `crates/auth/tests/streaming_token.rs`.
3. **NOTICE.** Entry 3.

## Deviations from the spec

None.

## Verification

Run on Windows with cargo 1.100.1:

| Command | Observed result |
|---|---|
| `cargo fmt --all --check` | exit 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | exit 0 |
| `cargo build --workspace --all-targets --locked` | exit 0 |
| `cargo test --workspace --locked` | exit 0, 40 tests passed (8 in `seriousx-app`; in `seriousx-auth` 15 unit tests, 7 device code tests, 5 Xbox token tests and 5 streaming token tests) |

Every test request goes to a `wiremock` server on a loopback address. The tests use made-up values.

Unverified:

- The request against the xHome service, and the shape of its response. The field names come from the reference's type definitions. Task T12 does the live check with the owner.
- Whether the service always marks one region as the default.

## Follow-up

None.
