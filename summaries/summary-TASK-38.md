# T38: ICE exchange in `signalling`

## Spec

[spec-TASK-38](../specs/spec-TASK-38.md)

## Work carried out

1. **Exchange.** `SignallingClient::exchange_ice` in `crates/signalling/src/ice.rs`: it sends the client's candidates, each as a JSON text in the form of the reference, waits for the console's candidates with the wait of T37, checks them and returns them.
2. **Dependency.** `signalling` depends on `core` for `IceCandidate`. Dependency rule 6 in [Architecture](../docs/architecture.md) says so.
3. **Error.** `SignallingError::InvalidRequest`, for a request body that cannot be written.
4. **Attribution.** `NOTICE` entry 14.
5. **Protocol.** Step 6 of the session flow in [Protocol](../docs/protocol.md).
6. **Learning.** [`serde_json`: a `Value` sorts its keys](../.learnings/serde-json-value-sorts-keys.md).

## Security

- No candidate is logged or part of an error. The log gives the number of candidates sent and received.
- A candidate of the console must be 1 to 512 bytes with no control character. Its `sdpMid` must be at most 16 printable characters. The list may hold 64 entries.

## Deviations from the spec

- A new error variant, `InvalidRequest`, which the spec did not name. Writing a candidate as a JSON text can fail in principle, and the crate has no `unwrap` outside its tests.

## Differences from the reference

- The client stops at a time limit, and a failed request for the candidates ends the exchange, as in T37.
- An empty list from the console is returned as it is. The reference prints a warning.

## Verification

| Check | Windows | Linux (WSL Ubuntu 24.04) |
|---|---|---|
| `cargo fmt --all --check` | pass | pass |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | pass | pass |
| `cargo build --workspace --all-targets --locked` | pass | pass |
| `cargo test --workspace --locked` | 184 passed, 0 failed | 200 passed, 0 failed |

Six tests are new, in `crates/signalling/tests/ice_exchange.rs`, against a local server. The first run failed with HTTP 404 on the request: the candidate texts had their keys in alphabetical order. The cause was named before the change (the `json!` macro sorts keys) and the change confirmed it; see the learning.

Unverified: every part of the exchange against the real service. The shape of the reply and the types of `sdpMid` and `sdpMLineIndex` come from the reference source, not from a recorded reply. Task T44 records one.

## Follow-up

- T39 decides whether to port the extra candidates that the reference derives from a Teredo address.
