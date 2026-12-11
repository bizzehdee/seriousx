# T148: The Windows backend

## Source

- [Phase 11](../tasks/task_phase_11.md); T145's Windows results.

## Behaviour

- A thread polls every 1 ms: Windows.Gaming.Input's `RawGameController` list (connections and disconnections); for a controller that is also a `Gamepad`, its `GamepadReading`; for others, its raw buttons, switches and axes mapped through T147's database (`03` USB bus, the controller's vendor, product and 0 version); a controller with neither is not offered.
- The guide button of a `Gamepad` from `XInputGetStateEx` (ordinal 100 of `xinput1_4.dll`), reading only slots in use: when one slot is in use, its guide bit; when more are, the slot whose vendor and product (`XInputGetCapabilitiesEx`, ordinal 108) match, and no guide button when that is not certain.
- Rumble: `Gamepad.Vibration` with all four motors, stopped when its time is up.
- Changes are sent to the reader as events; the reader waits on them.
- The log names the backend's controllers, without IDs that could identify the user.

## Tests

- Unit tests of the pieces that need no device: the reading's conversion, the guide-slot choice, the rumble's timing.
- On the Windows target machine with the owner's controller, a test-pattern session with `--input-system native`: buttons, sticks, triggers, guide, rumble. T145's open question, whether Windows.Gaming.Input reads within the client's window, is answered here.

## Done when

- The checks pass; the owner's run is reported.
