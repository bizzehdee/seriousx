# T64: Acceptance run on Linux, and the report of the measured delay per stage

## Spec

[spec-TASK-64](../specs/spec-TASK-64.md)

## Work carried out

1. **Acceptance run and record.** Ran `seriousx play --verbose` on the Linux machine, with its log in `target/probe/`. The owner read the overlay while the console showed moving video. Added `docs/decisions/m4-delay-per-stage.md` with the machine, the backends from the log, the readings, what each stage measures and what the overlay leaves out. Updated the Video stream and Latency overlay statuses in `docs/features.md`, with a revision row. No test added: the task is an acceptance run and a measurement.

## Deviations from the spec

- The spec asked for three readings, each of every row with mean and max and the frames per second. The owner gave the three means first and the three maxima in a second set, so a row's means and maxima come from different seconds. The record says so.
- The owner did not read the frames-per-second line. The record gives instead the frame rate from the log: 17,653 frames received in 294.9 seconds, about 59.9 per second. That counts frames received, not frames shown.
- Not in the spec: `tasks/bugs.md` now notes, under B3, that unplugging the keyboard during a session also makes the client follow the controller. The owner tried it during this run, because the session had started with the keyboard plugged in.

## Verification

- Test pattern on Linux, seen by the owner on 2026-12-10: the pattern moves and the overlay is readable.
- Live video on Linux, seen by the owner in this run and in three earlier runs the same day. The log of this run: `GPU selected adapter=AMD Radeon RX 6750 XT (RADV NAVI22) video_decode=true`, `playing decoder="gpu-video" renderer="wgpu"`, renderer present mode Mailbox, no warning or error, `Frames received: 17653 (0 after a gap in the stream)`.
- Overlay, read by the owner: decode mean 0.6 to 0.7 ms, present mean 0.9 ms, total mean 1.5 ms; decode max 0.8 to 1.0 ms, present max 1.3 to 1.6 ms, total max 2.3 to 2.6 ms.
- F3 hides and shows the overlay on Linux, seen by the owner.

## Follow-up

None.
