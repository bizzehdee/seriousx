# T146: The choice of input system

## Spec

[spec-TASK-146](../specs/spec-TASK-146.md)

## Work carried out

1. **Backend crate.** `crates/controllers-native` (`seriousx-controllers-native`): plain types (`ControllerId`, `Controller`, `Buttons` in the Xbox layout with the guide button, `Reading`, `Event`, `Motors`, `Rumble`), `NativeControllers` over the platform's backend (T148, T149), and an `Unsupported` error elsewhere. Direct dependencies `windows` 0.62.2 and `libc` 0.2.191, approved by the owner; both were already in the lock file.
2. **`input`.** `InputSystem` (`Compatible`, the default, and `Native`); `Gamepads` wraps either `gilrs`'s reader, unchanged and renamed `GilrsGamepads`, or `NativeGamepads`, which builds the same `GamepadState` through the same button maps, dead zone and trigger rest, keeps View and Menu as the guide button, and plays all four motors. `controller_names` takes the system.
3. **App.** `[input] system` (`compatible`, `native`), the settings window's "Input System" row with "Compatible" and "Native", `--input-system` of `play`, `PlayOptions.input_system` set by a save for the next session, the settings window's controller list and button reader by the file's system, and `seriousx controllers` by the file's system.
4. **Docs.** `docs/architecture.md` (the crate, and rule 7: `input` is the only crate that knows the controller backends), `docs/stack.md`, `docs/data.md`, `docs/features.md`.

## Deviations from the spec

- `seriousx controllers` reads the system from the configuration file; the spec did not name it.

## Verification

- Tests: the file's, the flag's and the settings window's names; saving writes the key and the default none; a native reading becomes the state the compatible system sends, with the button map and View with Menu; all four motors pass through and a still rumble stops; a press between two readings; the device choice.
- Windows checks passed (670 tests); WSL checks passed (695 tests).

## Not verified

- A session with "Native" on either target machine: T148's and T149's owner runs.

## Follow-up

None.
