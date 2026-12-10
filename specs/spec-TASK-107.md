# T107: Decision record for keyboard and mouse input

## Source

- Phase document: [Phase 7](../tasks/task_phase_7.md), and its open question on whether keyboard and mouse reach the console as such or as a gamepad.
- Features served: [Keyboard and mouse input](../docs/features.md#keyboard-and-mouse-input).
- Reference: `xbox-xcloud-player` at commit `a6511a64`, archived in `research/sources/xbox-xcloud-player-a6511a64/` (`src/input/mousekeyboard.ts`, `src/input/gamepad.ts`, `src/channel/input/packet.ts`, `src/channel/control.ts`, `src/example/stream.ts`).

## Scope

In scope:

- What the reference sends for keyboard and mouse, read from the archived source.
- One experiment against the owner's console: a build of `play` that sends keyboard and mouse frames in the reference's form, so that the owner can see whether the console acts on them.
- The decision record, `docs/decisions/m6-keyboard-mouse.md`.

Out of scope:

- Keyboard and mouse input as a feature, which is T108 in the form the owner decides.
- Merging the experiment's code. It lives on a local branch, `t107-experiment`, and is not merged; T108 writes the feature with tests.
- Touch input, which the reference also has.

## Units of work

1. **Desk check.** From the archived reference: the report types and byte layout of keyboard and mouse frames, the `gamepadChanged` message that attaches the device, which key code the reference sends, and its fallback that drives a gamepad from keys (`enable_keyboard` and `keyboard_mapping` in `src/input/gamepad.ts`). Done when the decision record holds these, with the file and lines each comes from.
2. **Experiment.** On the local branch `t107-experiment`, not merged: `InputPacketWriter` gets a keyboard report (report type 64; per frame the kind 2 for a virtual-key code, pressed, and the code) and a mouse report (report type 32; per frame X and Y movement and wheel as 32-bit little-endian values, the buttons byte with 1 left, 2 right and 4 middle, and 0 for relative), as in `src/channel/input/packet.ts`. `play` takes `--experiment-keyboard-mouse`; with it, the window's key presses and releases of letters, digits, Enter, Escape, Backspace, Tab, Space, the arrows, Shift, Control and Alt go out as Windows virtual-key codes, and the cursor's movement in the window (twice the movement, as the reference sends) and its left, right and middle buttons as mouse frames, after a `gamepadChanged` that attaches index 1. F3 stays the overlay's key and is not sent. The owner runs it on the dashboard: arrows, Enter and Escape to navigate; letters typed into a text field that opens the on-screen keyboard, such as search; the mouse moved and clicked. Done when the owner has reported what the console did with each.
3. **Record.** `docs/decisions/m6-keyboard-mouse.md` with the desk check, the experiment (its branch and commit, what was sent, what the owner saw), and the options for T108 that follow from it. The owner's decision on the open question goes into the phase document and into the Keyboard and mouse input entry of `docs/features.md`, each with a revision row. Done when the record exists and the owner has decided.

## Done when

- The decision record holds the desk check and the experiment's observed result.
- The owner has decided the form of keyboard and mouse input, and phase 7's open question is closed with it.
- No code of the experiment is on main.
