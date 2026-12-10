# T34: Transport trait in `core`

## Spec

[spec-TASK-34](../specs/spec-TASK-34.md)

## Work carried out

1. **Trait.** `Transport` in `crates/core/src/transport.rs`: the offer, the local candidates, the answer, the remote candidates, the next event, a send on a data channel, and a keyframe request.
2. **Types.** `Channel`, `IceCandidate`, `EncodedVideoFrame`, `TransportEvent` and `TransportError`, one file each.
3. **Dependencies.** `core` now uses `thiserror`, and `tokio` in its tests. Both were in the workspace already.
4. **Architecture.** The trait is in the core interfaces of [Architecture](../docs/architecture.md).

## Decisions

- **Pull, not push.** The caller asks for the next event. A frame is the return value of that call, so no queue and no callback sits between the transport and the decoder.
- **Sending while waiting.** The trait requires that `next_event` is safe to drop. A caller with input to send stops waiting, sends, and waits again. This needs no lock and no second task.
- **The future is not required to be `Send`.** Nothing moves a transport to another thread yet.
- **`IceCandidate` is in `core`.** `signalling` exchanges candidates and `transport` produces and consumes them. Neither depends on the other.
- **The labels and protocol strings of the channels are not in `core`.** They are wire details, and they stay in `transport`.

## Deviations from the spec

None.

## Verification

| Check | Windows | Linux (WSL Ubuntu 24.04) |
|---|---|---|
| `cargo fmt --all --check` | pass | pass |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | pass | pass |
| `cargo build --workspace --all-targets --locked` | pass | pass |
| `cargo test --workspace --locked` | 170 passed, 0 failed | 186 passed, 0 failed |

Three tests are new, in `crates/core/tests/transport.rs`. They drive a scripted transport through the trait. They show that the trait can be implemented without `str0m`. They do not test a real connection.

## Follow-up

- Audio packets are not in `TransportEvent`. Phase 6 adds them.
