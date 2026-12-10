# T60: Keyframe request on demand

## Source

- Phase document: [Phase 5](../tasks/task_phase_5.md).
- [Architecture](../docs/architecture.md#recovery-during-a-stream), step 4: "`pipeline` asks the console for a new keyframe through the transport."
- The reference asks only on the control channel, with the message `videoKeyframeRequested` (`src/channel/control.ts`, `requestKeyframeRequest`, archived under `research/sources/xbox-xcloud-player-a6511a64/`). The second recording shows a keyframe after each such request (the A4 and A5 record).

## Scope

In scope:

- `FrameSink::take` returns what the sink wants next: nothing, or a keyframe.
- When a sink wants a keyframe, the session loop sends the control-channel request at once, once the handshake is complete, and restarts the 5-second periodic timer.
- At most one request in each 500 ms: while a decoder waits for a keyframe, every frame asks again.
- `record`'s sink never asks.

Out of scope:

- `Transport::request_keyframe`, which sends an RTCP PLI. No run has shown that a console answers it, and the reference does not send it. It stays unused, as before.
- When a sink asks (T61).

## Done when

- Tests with the scripted transport: a sink that asks on the first frame makes the loop send one keyframe request on the control channel at once, with the periodic timer far away; two asks within 500 ms give one request; no request goes out before the handshake is complete.
- `record`'s tests pass with only the change of the sink's return type in the test sink.
- The checks pass on Windows and on Linux.
