# The dashboard takes no mouse; test the mouse in Edge

Established: 2026-12-10, from owner checks on the Linux machine (the T107 experiment, T108 and bug B6). Replaces the earlier entry that said the console ignores mouse frames on the dashboard.

- Keyboard frames of kind 2 with Windows virtual-key codes, attached at index 1 with `gamepadChanged`, navigate the dashboard (arrows, Enter, Escape) and type into a text field.
- Mouse frames in the reference's form, relative, from the same device, move the pointer of Microsoft Edge on the console.
- The dashboard shows no pointer and does nothing with a mouse, the client's or one plugged into the console.
- So to check the mouse, open Edge on the console (or a game that supports a mouse). A mouse that does nothing on the dashboard is not a fault.
