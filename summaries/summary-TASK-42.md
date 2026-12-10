# T42: H.264 frame assembly

## Spec

[spec-TASK-42](../specs/spec-TASK-42.md)

## Work carried out

1. **Frame.** `WebRtcTransport` turns each depacketised frame of the video section into an `EncodedVideoFrame`: the bytes in Annex B form, the RTP time, the arrival time, and the `contiguous` flag of `str0m`.
2. **Arrival time.** The transport records when each packet arrives and gives the newest arrival when `str0m` releases the frame.

No assembler was written. `str0m` reorders, asks for lost packets again and depacketises.

## Deviations from the spec

- The spec file was written after the code.
- One commit holds T35, T36, T39 and T42.
- **The arrival time can be later than the last packet of the frame.** When packets arrive out of order, `str0m` can release a frame while it handles a packet of a later frame. The time given is then that later packet's. It is never earlier than the frame's last packet.

## Verification

| Check | Windows | Linux (WSL Ubuntu 24.04) |
|---|---|---|
| `cargo fmt --all --check` | pass | pass |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | pass | pass |
| `cargo build --workspace --all-targets --locked` | pass | pass |
| `cargo test --workspace --locked` | 202 passed, 0 failed | 218 passed, 0 failed |

The loopback test sends frames of three NAL units: 7 bytes, 4 bytes and 4001 bytes, the last one split over several packets. The transport returns the same bytes, with the start codes, and an RTP time that the peer used.

Unverified:

- A real console's stream: its NAL unit types, its packetisation mode, and whether one release of `str0m` is always one picture (T46).
- Loss and reordering, and so the `contiguous` flag with the value false.
