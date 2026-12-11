# T87: Windows runs of the M1 to M7 acceptance tests

## Spec

[spec-TASK-87](../specs/spec-TASK-87.md)

## Work carried out

1. **Runs.** The owner ran the seven steps on the Windows target machine on 2026-12-11 and reported each result: sign-in and sign-out, the console list, a session, the test pattern, live video with sound and the controller, the recording in VLC, F3, sound in sync, rumble, F11, the window title following the game, and the stream view's recording. The rest of the list was reported as "all checks look good".
2. **Record.** Wrote `docs/decisions/m8-windows-acceptance.md`, with each check beside its Linux result. Bugs found during the runs: B13 to B17 in `tasks/bugs.md`, each with its own spec and summary.

## Deviations from the spec

- The spec named one build, at `604fe43`. The runs used builds from `ac3cff2` to `6fd3aa7`, as B14, B15 and B16 were fixed between them.
- The spec named `target\probe\t87.h264` for step 3, and the recorded-stream test on it. The owner's recordings were deleted after they played in VLC, so the test was not run.
- The overlay's delay readings were not taken; they stay with T95, as the spec allowed.
- Step 7 was started with `--verbose`, its log under `target\probe\`, to watch B15.

## Verification

- The owner's reports above, on 2026-12-11.

## Not verified

- The recorded-stream test on a recording of this build (T57's results stand).
- The B17 fix in the owner's hands: it came after the runs.

## Follow-up

- T95: the delay per stage on Windows.
- B15, open until a silent session's log is read.
