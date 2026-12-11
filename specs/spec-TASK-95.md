# T95: Report of the measured delay per stage on Windows

## Source

- Phase document: [Phase 9](../tasks/task_phase_9.md). Working rule 11 asks for the delay per stage at the end of M8.
- The Linux figures and what the overlay measures: [delay per stage](../docs/decisions/m4-delay-per-stage.md), from T64.

## Scope

In scope:

- One live session on the Windows target machine with the release build at `target\release\seriousx.exe` (the build the packages ship), started as `seriousx play --verbose` with its log in `target\probe\t95-play.log`, while the console shows moving video.
- Three readings of the overlay by the owner, at least 10 seconds apart, each with the decode, present and total rows' mean and max read together from one second, and the frames-per-second line.
- The figures in the Windows section of `docs/decisions/m4-delay-per-stage.md`: the date, the machine (GPU, driver, system), the backends and present mode from the log, the build, the three readings, and the comparison with Linux.

Out of scope:

- Any change to the overlay or the client.
- The delay outside the client, which the overlay does not measure.

## Units of work

1. **Readings.** The agent builds and gives the owner the command; the owner reads the overlay. Done when the three readings are reported.
2. **Record.** Read the backends and the frame count from the log; write the Windows section. Done when it holds the readings and the comparison.

## Done when

- `docs/decisions/m4-delay-per-stage.md` holds the owner's three Windows readings.
- The measured delay per stage on Windows is reported to the owner.
