# Phase 7: Input (M6)

## Goal

Read the gamepad. Send input packets. Handle rumble. This phase delivers [Gamepad input and rumble](../docs/features.md#gamepad-input-and-rumble) and [Keyboard and mouse input](../docs/features.md#keyboard-and-mouse-input). The owner must run the acceptance test against the real console.

## Tasks

- [x] T72: Decision record for the gamepad library: whether the SDL3 gamepad subsystem works beside `winit` or `gilrs` replaces it, with the version and licence of the library chosen.
- [x] T73: Gamepad state in `input`: the buttons, sticks and triggers of the connected gamepad, and its connect and disconnect events.
- [x] T74: Input packet encoding, ported from the reference code, with its `NOTICE` entry.
- [x] T75: Input send: one packet on the input channel at each gamepad state change, without waiting for a video frame.
- [x] T76: Rumble: decode the rumble messages from the console, ported from the reference code with its `NOTICE` entry, and play them on the gamepad.
- [x] T77: Acceptance run: the owner navigates the console dashboard and plays a game with a controller. Needs the owner. [Spec](../specs/spec-TASK-77.md) [Summary](../summaries/summary-TASK-77.md)
- [x] T107: Decision record for keyboard and mouse input: what the reference code sends in its keyboard and mouse frames on the input channel, whether a console acts on them, and, when it does not, how keys and the mouse map to a gamepad. The check against the console needs the owner. [Spec](../specs/spec-TASK-107.md) [Summary](../summaries/summary-TASK-107.md)
- [x] T108: Keyboard and mouse input in `input`, as keyboard frames with Windows virtual-key codes and mouse frames, attached with `gamepadChanged`, in the form of the [decision record](../docs/decisions/m6-keyboard-mouse.md), with a `NOTICE` entry for ported code. Chosen with `input_device = "keyboard and mouse"` or `--input-device "keyboard and mouse"`, which sends no controller's input. Every key with a virtual-key code is sent except F3 and F11; a click holds the pointer in the window and Ctrl and Alt together let it go; no wheel. [Spec](../specs/spec-TASK-108.md) [Summary](../summaries/summary-TASK-108.md)
- [x] T109: Choice of the input device: the setting `input_device` in the `[input]` table of `seriousx.toml`, and the option `--input-device` of `play` that replaces it for one run, name one controller by its name; the subcommand `seriousx controllers` prints the names. Only the chosen controller's input is sent; while it is not connected, the client sends no gamepad input and waits for it. Without the setting, the client follows the first connected device that has the A button, the Start button and both sticks (bug B3, fixed before this task). [Spec](../specs/spec-TASK-109.md) [Summary](../summaries/summary-TASK-109.md)
- [x] T123: The value "keyboard and mouse" of the input device setting, once T108 exists. Folded into T108 by the owner on 2026-12-10; ticked with T108. [Summary](../summaries/summary-TASK-108.md)
- [x] T115: Acceptance run: the owner navigates the console dashboard with keyboard and mouse, and changes the input device. Needs the owner. [Spec](../specs/spec-TASK-115.md) [Summary](../summaries/summary-TASK-115.md)

## Done when

- The owner can navigate the console dashboard and play a game with a controller.
- The owner can navigate the console dashboard with keyboard and mouse.
- The setting chooses which device's input is sent.

## Open questions

None. Decided on 2026-12-10 by the owner, from T107: keyboard and mouse reach the console as keyboard and mouse frames, not as a gamepad ([decision record](../docs/decisions/m6-keyboard-mouse.md)).

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-12-10 | Changed | T115 done, accepted by the owner; every task of the phase is done. |
| 2026-12-10 | Changed | T108 and T123 done: keyboard and mouse input, chosen with the input device setting. |
| 2026-12-10 | Changed | T108 takes in T123's setting value and names the keys, the pointer hold and its release, and no wheel, as the owner decided. |
| 2026-12-10 | Changed | The open question is closed: keyboard and mouse go to the console as keyboard and mouse frames, as the owner decided from T107; T108 names that form. |
| 2026-12-10 | Changed | T109 chooses a controller only, by name, in the configuration file and with an option, and waits for it; T123 added for the keyboard and mouse value. As the owner decided. |
| 2026-12-10 | Changed | T109: the device followed when no input device is set, as the owner decided after bug B3. |
| 2026-12-10 | Changed | T76 done: the owner felt the rumble in a game on Windows. |
| 2026-12-10 | Changed | T73 to T75 done: the Linux checks passed and the owner played with a controller. T76 waits for rumble in a game. |
| 2026-12-10 | Changed | The owner's first run with a controller: it works. T73 to T76 stay open until the Linux checks pass. |
| 2026-12-10 | Changed | T72 done: `gilrs`, as the owner decided. |
| 2026-12-10 | Added | T107 to T109 and T115: keyboard and mouse input and the choice of the input device, as the owner asked, with two done conditions and one open question. |
| 2026-12-10 | Added | Tasks T72 to T77 drafted. |
| 2026-12-10 | Created | Goal and done conditions from milestone M6 of the owner's handover. |
