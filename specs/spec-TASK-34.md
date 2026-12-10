# T34: Transport trait in `core`

## Source

- Phase document: [Phase 4](../tasks/task_phase_4.md).
- [Architecture](../docs/architecture.md): rule 6 of the core interfaces ("Define a matching trait for the transport, so that `str0m` can be replaced"), the data path ("Steps 1 to 4 should run without a queue between them"), and the recovery rule that asks for a keyframe through the transport.
- [The A6 record](../docs/decisions/a6-data-channels.md) for the four data channels.

## Scope

In scope, all in `crates/core`:

- A `Transport` trait that covers what phase 4 needs: write the offer, give the local candidates, take the answer and the remote candidates, give the next event, send on a data channel, ask for a keyframe.
- The types the trait names: the data channel, the ICE candidate, the encoded video frame, the event and the error.
- `docs/architecture.md`: the trait in the core interfaces.

Out of scope:

- Any implementation of the trait (T35 onward). Audio. A decoder.

## Design

- **No queue.** `next_event` drives the socket and the timers until one event exists, and returns it to the caller. The caller hands a frame to the decoder itself. Nothing is buffered between the transport and its caller.
- **Sending while waiting.** `next_event` must be safe to cancel. A caller that has input to send stops waiting, sends, and waits again.
- **No runtime in `core`.** The trait returns a future and names no async runtime.
- **The frame.** One complete frame in Annex B form, the RTP time, the arrival time of the last packet, and whether it follows the previous frame without a gap.

## Done when

- The trait and its types build on Windows and Linux with no warning.
- A test double implements the trait in a test, which shows that the trait can be implemented and driven without `str0m`.
