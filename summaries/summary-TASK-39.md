# T39: Connection

## Spec

[spec-TASK-39](../specs/spec-TASK-39.md)

## Work carried out

1. **Answer and candidates.** `accept_answer` and `add_remote_candidate` of `WebRtcTransport`.
2. **Candidate forms.** `crates/transport/src/remote_candidate.rs` reads a candidate with or without the `a=` prefix, and with a space at its end.
3. **Teredo.** The same file adds the two IPv4 candidates that a Teredo address stands for, before the candidate itself. `NOTICE` entry 17.
4. **Events.** `Connected`, `ChannelOpen` by label, `ChannelMessage` and `Closed`.
5. **Sending.** `send` writes a binary message on an open channel. `request_keyframe` sends a PLI for the video section.

## Deviations from the spec

- The spec file was written after the code.
- One commit holds T35, T36, T39 and T42.

## Differences from the reference

- Teredo is recognised by the prefix `2001:0000::/32`, not by the text `2001`.
- The keyframe request here is an RTCP PLI. The reference asks on the control channel; that request belongs to T40.

## Verification

| Check | Windows | Linux (WSL Ubuntu 24.04) |
|---|---|---|
| `cargo fmt --all --check` | pass | pass |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | pass | pass |
| `cargo build --workspace --all-targets --locked` | pass | pass |
| `cargo test --workspace --locked` | 202 passed, 0 failed | 218 passed, 0 failed |

- The loopback test shows: the four channels open; the peer sees the labels `chat`, `control`, `input`, `message` with the protocol strings `chatV1`, `controlV1`, `1.0`, `messageV1`, all ordered; a message arrives in each direction; the keyframe request reaches the peer.
- Four unit tests cover the candidate forms. The Teredo test uses the example address of RFC 4380, section 5.2.
- Three more tests cover a send before a channel is open and two refused answers.

Unverified: the form of a real console's candidates, and whether a console answers on the Teredo-derived addresses (T44, T45).
