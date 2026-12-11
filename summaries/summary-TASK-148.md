# T148: The Windows backend

## Spec

[spec-TASK-148](../specs/spec-TASK-148.md)

## Work carried out

1. **Reading.** `crates/controllers-native/src/windows.rs`: a thread polls every 1 ms; it reads the list of `RawGameController`s every 500 ms for connections, each `Gamepad`'s `GamepadReading`, and other controllers' raw buttons, switches and axes through T147's database (USB bus, vendor, product, version 0).
2. **Guide button.** `XInputGetStateEx` (ordinal 100) on the slots in use, found again every second; `XInputGetCapabilitiesEx` (ordinal 108) matches a slot to a controller by vendor and product when several are connected, and gives no guide button when that is not certain.
3. **Rumble.** `Gamepad.Vibration` with all four motors, on and off as the console asks, stopped when it ends and when the backend stops.
4. **Unsafe code.** Loading `xinput1_4.dll` and its two ordinals, and the two calls, each with its reason.

## Deviations from the spec

- None.

## Verification

- Unit tests: the guide slot's choice with one and several controllers, a switch's hat bits, a gamepad reading's conversion.
- The owner's live session on the Windows target machine, 2026-12-11, with `--input-system native` and a PDP "Xbox One Game Controller" on USB: every button, both sticks and both triggers worked, the guide button opened the console's guide, and the controller rumbled. The log showed the controller connected and followed, and the session at about 61 frames per second.
- Windows checks passed (670 tests); WSL checks passed (695 tests).

## Not verified

- The trigger motors: the owner did not compare them in this run, and many wired PDP controllers have none. To be checked in T152, preferably with a Microsoft controller.
- A controller that is not an Xbox controller, read through the database.
- Several controllers at once, and the guide slot's match among them.

## Follow-up

None.
