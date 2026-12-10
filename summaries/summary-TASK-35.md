# T35: `str0m` transport driver

## Spec

[spec-TASK-35](../specs/spec-TASK-35.md)

## Work carried out

1. **Transport.** `WebRtcTransport` in `crates/transport/src/webrtc.rs` implements the `Transport` trait of `core` with `str0m`.
2. **Loop.** `next_event` sends what `str0m` wants sent, then waits for a packet or for the time `str0m` names, hands it over, and returns the first event the caller has a use for.
3. **Local address.** `crates/transport/src/local_address.rs` asks the operating system for the address of the default route. No packet is sent.
4. **Dependencies.** `crates/transport` uses `tokio` with the features `macros`, `net` and `time`, and `tracing`. Both were in the workspace.

## Decisions

- **Sending never waits.** A packet that the socket cannot take at once is dropped, as the network may drop any packet. This keeps `next_event` safe to cancel.
- **A lost ICE connection closes the transport.** `str0m` can recover from it; the client does not try until phase 10.
- **A packet that is not WebRTC is ignored**, not an error. Anything can send to an open UDP port.
- **IPv4 only.** The socket is bound to the IPv4 interfaces.

## Deviations from the spec

- The spec file was written after the code. The design in it is the design that was built.
- One commit holds T35, T36, T39 and T42.

## Verification

| Check | Windows | Linux (WSL Ubuntu 24.04) |
|---|---|---|
| `cargo fmt --all --check` | pass | pass |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | pass | pass |
| `cargo build --workspace --all-targets --locked` | pass | pass |
| `cargo test --workspace --locked` | 202 passed, 0 failed | 218 passed, 0 failed |

`crates/transport/tests/loopback.rs` connects the transport to a second `str0m` peer on the loopback interface: ICE, DTLS and SCTP complete, in about 0.2 seconds.

Unverified:

- Everything against a console (T45).
- The address of the default route on a machine with a VPN or with several networks. The socket listens on every IPv4 interface, so a wrong address in the candidate does not stop the console from reaching the client once the client has sent to it. This reasoning is not tested.
- Behaviour under packet loss. The loopback interface loses nothing.
