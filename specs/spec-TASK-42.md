# T42: H.264 frame assembly

## Source

- Phase document: [Phase 4](../tasks/task_phase_4.md).
- [Architecture](../docs/architecture.md): "`transport` receives packets and assembles one complete H.264 frame", and `VideoFrame::received_at` ("last packet of the frame arrived").
- [The `str0m` desk check](../docs/decisions/m3-str0m-desk-check.md#what-the-driver-needs-from-the-release).

## Scope

In scope, in `crates/transport`:

- One `EncodedVideoFrame` per video frame: the frame in Annex B form, its RTP time, the arrival time of its last packet, and whether it follows the previous frame without a gap.

Out of scope:

- Writing the frames to a file (T43). Decoding (phase 5). Audio (phase 6).

## Design

- `str0m` assembles the frame: in its frame mode it reorders the packets, asks for lost ones again, and releases one depacketised frame in Annex B form. The client adds no second assembler.
- `str0m` gives the arrival time of the first packet. The client records when each packet arrives, and gives the newest arrival at the moment the frame is released.

## Done when

- The loopback test of T35 sends a frame of three NAL units, one of them larger than a packet, and the transport returns the same bytes.
