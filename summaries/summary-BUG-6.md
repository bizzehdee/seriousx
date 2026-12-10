# B6: The console does nothing with the mouse

## Spec

[spec-BUG-6](../specs/spec-BUG-6.md)

## Work carried out

1. **Is the dashboard a valid test?** In a session with `play --input-device "keyboard and mouse"`, the owner opened Microsoft Edge on the console, and its pointer followed the client's mouse. The owner also reported that a USB mouse plugged into the console gives no pointer and no effect on the dashboard. The session log showed the keyboard and mouse attached at index 1, no controller followed and no warning; it was deleted afterwards.
2. **Result.** Candidate 1 is confirmed: the dashboard takes no mouse. The client's mouse frames work, so candidates 2 to 5 are ruled out and the bug is closed as not a fault of the client.
3. **Record.** B6's diagnosis and status; the mouse's status in `docs/features.md`, with a revision row; a section in `docs/decisions/m6-keyboard-mouse.md`; the learning `console-ignores-mouse-on-dashboard.md` replaced by `dashboard-takes-no-mouse.md`, with its index row.

## Deviations from the spec

- Unit 1 asked whether a USB mouse on the console works in Edge. That was not reported, and was not needed: the client's mouse worked in Edge.
- Units 2 and 3 were not carried out, as the spec allows when the fault is not the client's. No code changed, so no regression test was written.

## Verification

- The owner's reports, above.
- No code changed; the tests were not run again for this bug.
- Unverified: the mouse in a game that supports mouse and keyboard; how a click and the movement's scale feel in use (the movement is twice the raw movement, as in the reference).

## Follow-up

None.
