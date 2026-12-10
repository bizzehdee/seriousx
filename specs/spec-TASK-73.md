# T73: Gamepad state in `input`

## Source

- Phase document: [Phase 7](../tasks/task_phase_7.md).
- [Gamepad desk check](../docs/decisions/m6-gamepad-desk-check.md): `gilrs` 0.11.2, approved; the reference's mapping and dead zone (`src/input/gamepad.ts`).

## Scope

In scope:

- `Gamepads` in `input`: reads gamepads through `gilrs` and follows one, the first that is connected. It gives each change of that gamepad: connected, disconnected, or its new state. When the followed gamepad goes, the next connected one is followed.
- The state, as `GamepadState`: `gilrs`'s South, East, West and North as A, B, X and Y; its left and right triggers as the shoulders; Select as View, Start as Menu, Mode as Nexus; the stick clicks and the four directions; the analogue triggers from `LeftTrigger2` and `RightTrigger2`; the sticks with a dead zone of 0.2 on each axis, rescaled outside it, as the reference does.
- View and Menu held together stand for Nexus, as in the reference, for gamepads whose guide button cannot be read (Windows.Gaming.Input has none).
- The `gilrs` pin enters the workspace manifest.

Out of scope:

- Sending (T75). Rumble (T76). The choice of a gamepad (T109).

## Design

- The mapping is a function of a reading, so that it is tested without a gamepad.
- `GamepadState` holds the sticks with up as positive. On Windows `gilrs` passes on Windows.Gaming.Input's values, where up is positive; on Linux the direction is not verified, and the owner's run shows it.

## Done when

- Tests of the mapping with made-up readings: each button to its bit; the dead zone and the rescaling; the triggers; View and Menu together as Nexus.
- The checks pass on Windows, and on Linux once `libudev-dev` is installed.
