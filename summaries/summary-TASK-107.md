# T107: Decision record for keyboard and mouse input

## Spec

[spec-TASK-107](../specs/spec-TASK-107.md)

## Work carried out

1. **Desk check.** Read `input/mousekeyboard.ts`, `input/gamepad.ts`, `channel/input/packet.ts`, `channel/control.ts` and `example/stream.ts` from the archived reference. The record gives the attach message, the report types, the mouse and keyboard sections byte by byte, and the fallback that drives a gamepad from keys, each with its file and lines.
2. **Experiment.** On the local branch `t107-experiment`, commit `9a19643`, not merged: keyboard and mouse reports on `InputPacketWriter`, an `ExperimentInput` channel from the window to the session, `gamepadChanged` for index 1, and `play --experiment-keyboard-mouse`. The owner ran it on the Linux machine and reported: "arrows and enter work, typing works, mouse does nothing".
3. **Record.** Added `docs/decisions/m6-keyboard-mouse.md`. The owner decided that T108 sends keyboard and mouse frames. Phase 7's open question is closed with that decision, T108 names the form, and the Keyboard and mouse input entry of `docs/features.md` describes it, each with a revision row.

## Deviations from the spec

- The spec named Escape among the keys to try for navigation. The owner's report does not mention it, so whether the console acts on Escape is not known.
- The experiment's log, which records each key sent, was not read: the owner stopped that step. So what was sent is known from the code, not checked against the log.
- The experiment's tests were not updated, and it was not run through `clippy`: its code is not merged.

## Verification

- The experiment built with `cargo build -p seriousx-app --locked`.
- The owner's report on the console, quoted above.
- The branch merged to main holds no code of the experiment: this task changes only documents.
- Unverified: mouse frames in a game that supports mouse and keyboard, and with the pointer locked to the window.

## Follow-up

None. T108 carries the decision.
