# T64: Acceptance run on Linux, and the report of the measured delay per stage

## Source

- Phase document: [Phase 5](../tasks/task_phase_5.md).
- Features served: [Video stream](../docs/features.md#video-stream), [Test-pattern decoder](../docs/features.md#test-pattern-decoder) and [Latency overlay](../docs/features.md#latency-overlay). Working rule 11 in [Working rules](../docs/working-rules.md) asks for the delay per stage at the end of M4.

## Scope

In scope:

- The owner's check of 2026-12-10 that `play --decoder=test-pattern` shows the moving test pattern and a readable overlay on Linux.
- One live session with `seriousx play --verbose` on the Linux machine, in which the owner reads the overlay three times, at least 10 seconds apart, while the console shows moving video.
- A new decision record, `docs/decisions/m4-delay-per-stage.md`, with the figures.
- The Linux status of Video stream and Latency overlay in `docs/features.md`, with a revision row.

Out of scope:

- Any change to code.
- The Linux status of Audio stream and Gamepad input and rumble.
- A limit on the delay: open question R4 in [Constraints](../docs/constraints.md) is the owner's.
- Delay figures for Windows, which were not recorded in M4.

## Units of work

1. **Acceptance run and record.** Start `seriousx play --verbose`, with its log under `target/probe/`. The owner presses F3 and reads, three times, the overlay's rows: decode, present and total, each with mean and max in milliseconds, and the frames per second. Add `docs/decisions/m4-delay-per-stage.md` with the date, the machine (GPU, driver, system), the decoder, renderer and present mode from the log, the three readings, what each stage measures (from `crates/pipeline/src/delay_meter.rs`), and what the overlay does not measure: the network, the time before the frame's last packet, and the display's own delay after the hand-over. Update the Video stream and Latency overlay statuses in `docs/features.md` and add the revision row. Done when the record holds the three readings and the statuses state the Linux result.

## Done when

- Live video appeared in a window on Linux, the test pattern showed with `--decoder=test-pattern`, and the overlay showed the delay per stage, each seen by the owner.
- `docs/decisions/m4-delay-per-stage.md` holds the owner's three readings.
- The measured delay per stage is reported to the owner.
