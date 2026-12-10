# Phase 7: Input (M6)

## Goal

Read the gamepad. Send input packets. Handle rumble. This phase delivers [Gamepad input and rumble](../docs/features.md#gamepad-input-and-rumble) and [Keyboard and mouse input](../docs/features.md#keyboard-and-mouse-input). The owner must run the acceptance test against the real console.

## Tasks

- [x] T72: Decision record for the gamepad library: whether the SDL3 gamepad subsystem works beside `winit` or `gilrs` replaces it, with the version and licence of the library chosen.
- [x] T73: Gamepad state in `input`: the buttons, sticks and triggers of the connected gamepad, and its connect and disconnect events.
- [x] T74: Input packet encoding, ported from the reference code, with its `NOTICE` entry.
- [x] T75: Input send: one packet on the input channel at each gamepad state change, without waiting for a video frame.
- [x] T76: Rumble: decode the rumble messages from the console, ported from the reference code with its `NOTICE` entry, and play them on the gamepad.
- [ ] T77: Acceptance run: the owner navigates the console dashboard and plays a game with a controller. Needs the owner.
- [ ] T107: Decision record for keyboard and mouse input: what the reference code sends in its keyboard and mouse frames on the input channel, whether a console acts on them, and, when it does not, how keys and the mouse map to a gamepad. The check against the console needs the owner.
- [ ] T108: Keyboard and mouse input in `input`, in the form that T107 decides, with a `NOTICE` entry for ported code.
- [ ] T109: Choice of the input device: a setting that names one of the connected controllers, or keyboard and mouse. Only the chosen device's input is sent. Without the setting, the client follows the first connected device that has the A button, the Start button and both sticks, so that a keyboard interface listed as a gamepad is never followed (bug B3).
- [ ] T115: Acceptance run: the owner navigates the console dashboard with keyboard and mouse, and changes the input device. Needs the owner.

## Done when

- The owner can navigate the console dashboard and play a game with a controller.
- The owner can navigate the console dashboard with keyboard and mouse.
- The setting chooses which device's input is sent.

## Open questions

- Whether keyboard and mouse reach the console as keyboard and mouse, or as a gamepad that the keys and the mouse drive. T107 gathers the evidence; the owner decides.

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-12-10 | Changed | T109: the device followed when no input device is set, as the owner decided after bug B3. |
| 2026-12-10 | Changed | T76 done: the owner felt the rumble in a game on Windows. |
| 2026-12-10 | Changed | T73 to T75 done: the Linux checks passed and the owner played with a controller. T76 waits for rumble in a game. |
| 2026-12-10 | Changed | The owner's first run with a controller: it works. T73 to T76 stay open until the Linux checks pass. |
| 2026-12-10 | Changed | T72 done: `gilrs`, as the owner decided. |
| 2026-12-10 | Added | T107 to T109 and T115: keyboard and mouse input and the choice of the input device, as the owner asked, with two done conditions and one open question. |
| 2026-12-10 | Added | Tasks T72 to T77 drafted. |
| 2026-12-10 | Created | Goal and done conditions from milestone M6 of the owner's handover. |
