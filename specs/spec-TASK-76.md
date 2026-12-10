# T76: Rumble

## Source

- Phase document: [Phase 7](../tasks/task_phase_7.md).
- The reference: `src/channel/input.ts` (`onMessage`, the Vibration report) and `src/input/gamepad.ts` (`handleVibration`), commit `a6511a64`, archived.
- [Gamepad desk check](../docs/decisions/m6-gamepad-desk-check.md#decision): `gilrs` rumbles the two main motors only.

## Scope

In scope:

- `Rumble` in `input`: decodes a Vibration report of the input channel (report type 128, at least 13 bytes): the gamepad's index, the four motors in percent, the duration, the delay and the repeat count. Anything else is not a rumble.
- The two motors that `gilrs` drives: the strong one from the left motor, the weak one from the right motor with the trigger motors blended in, as the reference does for gamepads without trigger motors.
- `Gamepads::rumble`: plays it on the followed gamepad for the duration, again after each delay as many times as the report repeats. A rumble of nothing stops the one playing. A new rumble replaces the old.
- The session loop gives each rumble to the gamepad reader; the reader takes it within 10 ms.
- A `NOTICE` entry for the port.

Out of scope:

- The trigger motors themselves: `gilrs` cannot drive them.

## Done when

- Tests: a report with the reference's layout decodes to its values; a short report, and one of another type, are not rumbles; the blend gives the reference's weak motor for chosen values; the session loop hands a rumble on.
- By the owner: the gamepad rumbles in a game that rumbles.
- The checks pass on Windows, and on Linux once `libudev-dev` is installed.
