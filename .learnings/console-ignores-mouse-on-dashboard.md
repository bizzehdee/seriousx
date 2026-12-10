# The console acts on keyboard frames and ignores mouse frames on the dashboard

Established: 2026-12-10, from two owner checks on the Linux machine (the T107 experiment and T108).

- Keyboard frames of kind 2 with Windows virtual-key codes, attached at index 1 with `gamepadChanged`, navigate the dashboard (arrows, Enter, Escape) and type into a text field.
- Mouse frames in the reference's form, relative, sent from the same device while the pointer was held in the window, gave no pointer and no effect on the dashboard. The session log showed no warning.
- Not known: whether the console acts on mouse frames in a game that supports mouse and keyboard, or whether it needs something the reference does not send.
- So a report that "the mouse does nothing" on the dashboard is the known state, not a new defect. Test the mouse in a game before treating it as a bug.
