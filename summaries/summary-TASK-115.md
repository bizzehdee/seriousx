# T115: Acceptance run with keyboard and mouse

## Spec

[spec-TASK-115](../specs/spec-TASK-115.md)

## Work carried out

1. **Record.** The owner reported on 2026-12-10: "115 is fine". T115 is ticked, and phase 7 is marked done.

## Deviations from the spec

None.

## Verification

The acceptance rests on the owner's checks of that day, all on Linux:

- T109: `seriousx controllers` listed the controller; a session with its name followed it, and one with an unknown name followed none. The input device was changed between sessions.
- T108: with `--input-device "keyboard and mouse"`, the arrows, Enter, Escape and typing worked on the dashboard, and the controller did nothing.
- B6: the client's mouse moved the pointer of Microsoft Edge on the console. The dashboard takes no mouse, also from a mouse plugged into the console, so the phase's done condition "navigate the console dashboard with keyboard and mouse" holds for the keyboard on the dashboard and for the mouse in Edge.

No test was run: nothing in the code changed.

## Follow-up

None.
