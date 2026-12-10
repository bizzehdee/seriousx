# M6: Keyboard and mouse input

Task T107 in [Phase 7](../../tasks/task_phase_7.md). It answers the phase's open question: whether keyboard and mouse reach the console as keyboard and mouse, or as a gamepad that the keys and the mouse drive.

## What the reference sends

From `xbox-xcloud-player` at commit `a6511a64`, archived in `research/sources/xbox-xcloud-player-a6511a64/src/`.

**Attaching the device.** `MouseKeyboard.attach` (`input/mousekeyboard.ts`, line 24) calls `sendGamepadState(index, true)`, which sends the same control-channel message as for a gamepad: `{"message": "gamepadChanged", "gamepadIndex": <index>, "wasAdded": true}` (`channel/control.ts`, lines 61 to 78). `detach` sends it with `wasAdded` false (line 53).

**Report types** (`channel/input/packet.ts`, lines 48 to 61): Gamepad 2, Pointer 4, Mouse 32, Keyboard 64. A packet's report type is the OR of the sections it carries, and the sections follow the 14-byte header in the order metadata, gamepad, pointer, mouse, keyboard (lines 381 to 385).

**Mouse section** (lines 160 to 162 and 316 to 341): one byte with the frame count, then 18 bytes a frame: X, Y, WheelX and WheelY, each written as a 32-bit little-endian value (`setUint32`, so a negative movement goes out as its two's complement), then a buttons byte and a byte that the source comments as "0 = Relative, 1 = Absolute". The reference sends the browser's `movementX` and `movementY` times 2, the browser's `buttons` (1 left, 2 right, 4 middle), and 0 (`input/mousekeyboard.ts`, lines 65 to 86). It never sends the wheel: `onPointerScroll` only logs. It locks the pointer on a click (`requestPointerLock`).

**Keyboard section** (lines 164 to 166 and 344 to 368): one byte with the frame count, then 3 bytes a frame: the kind, commented "1 = Known, 2 = VKey, 3 = AppCommand, 0 = Unknown", always 2; 1 for pressed or 0 for released; and the browser's `keyCode` (`input/mousekeyboard.ts`, lines 92 to 107). The experiment below sent Windows virtual-key codes in that byte, and the console acted on them; that a browser's `keyCode` is the same code for every key was not checked.

**The fallback.** The reference's `Gamepad` takes `enable_keyboard`, which drives a gamepad from keys with `keyboard_mapping` (`input/gamepad.ts`, lines 37 to 55): Enter A, Backspace B, x X, y Y, the arrows the D-pad, `[` and `]` the shoulders, `l` and `r` the thumbsticks' buttons, `-` and `=` the triggers, m Menu, v View, n Nexus.

## Experiment

On 2026-12-10, on the Linux machine, with a build of `play` on the local branch `t107-experiment` (commit `eb3e0c9`, not merged). It attached the keyboard and mouse at index 1 with `gamepadChanged`, beside the controller at index 0, and sent:

- each press and release of a letter, a digit, Enter, Escape, Backspace, Tab, Space, an arrow, Shift, Control or Alt in the window, as one keyboard frame of kind 2 with the Windows virtual-key code;
- each movement of the cursor in the window, twice the movement in pixels, and each change of the left, right and middle buttons, as one mouse frame with relative 0.

The owner's report, on the dashboard: "arrows and enter work, typing works, mouse does nothing". So the console acts on keyboard frames: the arrows and Enter navigate, and letters typed reach a text field. Mouse frames had no effect seen on the dashboard. Not tested: Escape and the other keys on their own, mouse frames in a game that supports mouse and keyboard, and the pointer locked to the window.

## Decision

The owner decided on 2026-12-10 that T108 sends keyboard and mouse as keyboard and mouse frames, in the reference's form, not as a gamepad. The mouse is sent although the dashboard ignores it, for games that may use it; whether any does is not known.

## After T108: the mouse

On 2026-12-10, bug B6. With keyboard and mouse chosen, the owner opened Microsoft Edge on the console, and its pointer followed the mouse that the client sent. A USB mouse plugged into the console gives no pointer and no effect on the dashboard. So the mouse frames work, and the dashboard is not a place to test them: the experiment's "mouse does nothing" was the dashboard's, not the client's.
