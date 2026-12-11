# T146: The choice of input system

## Source

- [Phase 11](../tasks/task_phase_11.md). The owner's choices on 2026-12-11: the setting "Input System" with the options "Compatible" (`gilrs`, the default) and "Native"; the key `[input] system` with the values `compatible` and `native`; the flag `--input-system`. The native system lives in its own backend crate, which gives plain readings, and `input` picks between the two (approved as an architecture change); `windows` 0.62.2 and `libc` 0.2.191 approved as its direct dependencies.

## Behaviour

- `crates/controllers-native` (`seriousx-controllers-native`), a backend crate: unsafe code allowed, with `#![deny(unsafe_op_in_unsafe_fn)]`. It depends on no project crate. Its types: a controller's ID and name, a `Reading` (the Xbox layout's buttons, the guide button among them, both sticks from -1 to 1, both triggers from 0 to 1), connection and disconnection events, and a rumble of four motors played for a time. On a system it does not support, it reports that.
- `input`: an `InputSystem` of `Compatible` and `Native`. `Gamepads::new` takes it; with `Native` it reads the native crate and builds the same `GamepadState` as today, through the same button maps and dead zone, and plays the console's four rumble motors as they are, without folding the trigger motors into the body's. `controller_names` takes it too. `Compatible` is unchanged.
- The app: `[input] system` in `config.rs`, `config_edit`, the settings window's "Input System" row, `--input-system` of `play`, `PlayOptions`; it applies from the next session.
- `docs/architecture.md`: the crate, and the rule that `input` is the only crate that knows the controller backends.

## Tests

- The file's and the flag's names; the settings window's names; saving writes the key, the default none.
- A native `Reading` becomes the `GamepadState` that `gilrs` would give for the same controls; the button maps apply; the four motors pass through.

## Done when

- The tests and the Windows and WSL checks pass, with `Compatible` behaving as before.
