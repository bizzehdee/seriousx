# T40: Handshake on the control channel and on the input channel

## Spec

[spec-TASK-40](../specs/spec-TASK-40.md)

## Work carried out

1. **Handshake.** `Handshake` in `crates/transport/src/handshake.rs` reads the events of any `Transport` and sends each step when it is due.
2. **Messages.** `crates/transport/src/handshake_messages.rs`: the `Handshake` message, the three control messages, the keyframe request, the six configuration messages and the 15-byte client metadata packet.
3. **For T43.** `keyframe_request()` and `KEYFRAME_INTERVAL` (5 seconds) are public.
4. **Dependencies.** `uuid = "=1.29.3"` with the features `std` and `v4`, as the owner approved on 2026-12-10. `crates/transport` also uses `serde` and `serde_json`, which were in the workspace. `Cargo.lock` gains no package: `uuid` 1.29.3 was in it already.
5. **Attribution.** `NOTICE` entry 18.
6. **Protocol.** Step 8 of the session flow in [Protocol](../docs/protocol.md).

## What the task name leaves out

The task names the control channel and the input channel. In the reference the handshake starts on the **message** channel, and the control and input steps follow the console's acknowledgement there. All three are built.

## Fixed values

The handshake ID, the access key and the install ID are constants of the reference client, in `handshake_messages.rs` and nowhere else. They are public in the reference source. They identify the client software, like the client ID of risk K1, and not the user.

## Deviations from the spec

None.

## Differences from the reference

- The client waits for the control and input channels to be open before it sends on them. The reference drops a message when its channel is not open.
- The time in the client metadata packet counts from the start of the handshake object. The reference uses the time since the page loaded.
- Later console messages are logged by type and target and are not answered. The reference answers a disconnect request and a message dialog.

## Verification

| Check | Windows | Linux (WSL Ubuntu 24.04) |
|---|---|---|
| `cargo fmt --all --check` | pass | pass |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | pass | pass |
| `cargo build --workspace --all-targets --locked` | pass | pass |
| `cargo test --workspace --locked` | 214 passed, 0 failed | 230 passed, 0 failed |

Twelve unit tests are new. They use a test double of the transport and compare each text with the text the reference writes.

Unverified: every step against a console. Whether the console needs each of the messages, and what it sends after the handshake, is not known (T45).

## Follow-up

- Answer the console's disconnect request (`serverInitiatedDisconnect`), so that a stream ends cleanly when the console ends it.
- Phase 7 may move the client metadata packet to the `input` crate, with the other input packets.
