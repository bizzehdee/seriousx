# T41: Keepalive requests

## Spec

[spec-TASK-41](../specs/spec-TASK-41.md)

## Work carried out

1. **Request.** `SignallingClient::send_keepalive` in `crates/signalling/src/keepalive.rs`: a POST request with an empty body. It returns `Keepalive::Active` or `Keepalive::Ended`.
2. **Interval.** `KEEPALIVE_INTERVAL`, 30 seconds, the value of the reference.
3. **Client.** `Request::PostEmpty`, a POST request without a body.
4. **Attribution.** `NOTICE` entry 15.
5. **Protocol.** Step 9 of the session flow in [Protocol](../docs/protocol.md).

## Deviations from the spec

None.

## Differences from the reference

- The reference treats a failure status with any JSON body as a normal reply. The client reports a failure status as an error, unless the body has one of the two codes that end the keepalive.

## Verification

| Check | Windows | Linux (WSL Ubuntu 24.04) |
|---|---|---|
| `cargo fmt --all --check` | pass | pass |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | pass | pass |
| `cargo build --workspace --all-targets --locked` | pass | pass |
| `cargo test --workspace --locked` | 188 passed, 0 failed | 204 passed, 0 failed |

Four tests are new, in `crates/signalling/tests/keepalive.rs`, against a local server.

Unverified: the request against the real service, and the status that the service sends with the two codes. The reference reads the code whatever the status is, and so does the client.

## Follow-up

- Nothing sends the request on a timer yet. T43 adds the timer to the loop that runs a stream.
