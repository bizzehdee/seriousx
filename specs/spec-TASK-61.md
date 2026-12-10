# T61: Recovery in `pipeline`

## Source

- Phase document: [Phase 5](../tasks/task_phase_5.md).
- [Architecture](../docs/architecture.md#recovery-during-a-stream), steps 1 to 5, and rule 5 of the core interfaces.

## Scope

In scope:

- `RecoveringDecoder` in `pipeline`: the selected decoder, and the way back after an error.
  - A picture: given to the caller. A decoder that has given a picture has recovered.
  - `DecodeError::KeyframeRequired`: the decoder stays; the caller is told to ask for a keyframe.
  - `DecodeError::Failed`: the decoder is dropped. The next candidate after it that works on the device takes its place; without an override, a backend meant for overrides only is skipped. When no candidate remains, the same decoder is built again, one time. Then the caller is told to ask for a keyframe.
  - A decoder that fails again after it was built again, before it gave a picture, ends recovery with an error that names the decoder and the reason.
- Each step is logged at `warn`, with the decoder's name and the error's text.
- `play`: its sink uses `RecoveringDecoder`, asks for a keyframe when told to (T60), and ends the session with the reason when recovery fails.

Out of scope:

- A forced decoder error (T97, phase 10). Reconnect (T96).

## Design

- "One time" counts from the decoder's last picture, so that two faults hours apart do not end a session.
- The candidate list is given to `RecoveringDecoder` by `pipeline`; tests give it backends of their own, which fail on demand.

## Done when

- Tests without a GPU, with backends that fail on demand: a keyframe request does not replace the decoder; a failure moves to the next candidate; a failure with no next candidate builds the same decoder again; a second failure before a picture ends recovery with the reason; a picture between two failures allows another rebuild; an override-only backend is skipped without an override.
- The checks pass on Windows and on Linux.
- By hand: `seriousx play` still shows the console (the owner).
