# T37: SDP exchange in `signalling`

## Spec

[spec-TASK-37](../specs/spec-TASK-37.md)

## Work carried out

1. **Exchange.** `SignallingClient::exchange_sdp` in `crates/signalling/src/sdp.rs`: it sends the offer with the body of the reference, waits for the answer, checks it and returns it.
2. **Wait.** `exchange_response` in `crates/signalling/src/exchange_response.rs`: it asks for the console's reply at an interval until the service has it or the time limit has passed. HTTP 204 means "not yet". T38 uses the same wait.
3. **Error.** `SignallingError::ExchangeTimedOut`.
4. **Attribution.** `NOTICE` entry 13.
5. **Protocol.** Step 5 of the session flow in [Protocol](../docs/protocol.md).

## Security

- The offer and the answer are never logged and never part of an error. The log has two lines, "SDP offer sent" and "SDP answer received", with no content.
- The answer must be 1 to 65536 bytes and hold no control character other than a line end. The response body is limited to 1 MiB by the HTTP exchange, as before.

## Deviations from the spec

None.

## Differences from the reference

- The client stops at a time limit. The reference waits without one.
- A failed request for the answer ends the exchange. The reference tries again.
- The `sdpType` field of the reply, if the console sends one, is not read.

## Verification

| Check | Windows | Linux (WSL Ubuntu 24.04) |
|---|---|---|
| `cargo fmt --all --check` | pass | pass |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | pass | pass |
| `cargo build --workspace --all-targets --locked` | pass | pass |
| `cargo test --workspace --locked` | 178 passed, 0 failed | 194 passed, 0 failed |

Eight tests are new: seven in `crates/signalling/tests/sdp_exchange.rs` against a local server, and one unit test of the answer check.

Unverified: every part of the exchange against the real service. The shape of the reply (`exchangeResponse` as a JSON text with an `sdp` field) comes from the reference source, not from a recorded reply. Task T44 records one.

## Follow-up

- The caller chooses the time limit. T43 sets it.
