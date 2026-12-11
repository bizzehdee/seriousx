# T95: Report of the measured delay per stage on Windows

## Spec

[spec-TASK-95](../specs/spec-TASK-95.md)

## Work carried out

1. **Readings.** The owner read the overlay three times in a live session on the Windows target machine on 2026-12-11 and reported each reading's three means and three maxima.
2. **Record.** Wrote the Windows section of `docs/decisions/m4-delay-per-stage.md`, with the readings, the comparison with Linux, and what this run does not show; the Latency overlay status in `docs/features.md` points to both systems' figures.

## Deviations from the spec

- No log: `target\probe\t95-play.log` was not written, so the session was not started with the spec's command. The GPU, backends, present mode and build of this session are not confirmed; the record names the client's default on this machine and says so.
- The frames-per-second line was not read.
- Reading 3's means do not add up (1.3 + 1.9 against a total of 3.0 ms); the record says its lines were most likely read across one of the overlay's refreshes.

## Verification

- The owner's three readings, as reported.

## Result reported to the owner

About 2.7 to 3.0 ms on average and at most 5.1 ms between a frame's last packet and its hand-over to the display, about twice the Linux figures, under a third of a frame interval at 60 frames per second.

## Not verified

- The build and the backends of the session, and its frame rate.
- Why Windows takes about twice as long as Linux.

## Follow-up

None.
