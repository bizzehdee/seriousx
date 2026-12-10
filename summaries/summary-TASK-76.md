# T76 summary: rumble

Spec: [spec-TASK-76](../specs/spec-TASK-76.md). Finished on 2026-12-10. Commit `52d3931`.

## What was done

- `Rumble` (`crates/input/src/rumble.rs`): decodes the Vibration report; `dual_motors` blends the trigger motors into the weak motor as the reference does.
- `Gamepads::rumble`: a `gilrs` effect of both motors for the duration, repeated after each delay as the report says; a new rumble replaces the old, a still one stops it.
- `live_session`: `GamepadChannel` carries the changes one way and the rumble the other; Vibration reports on the input channel go to the reader. `play`'s reader takes them within 10 ms.
- `NOTICE` entry 20.

## Checks

Run on 2026-12-10 on Windows, each with exit code 0: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --workspace --all-targets --locked`, `cargo test --workspace --locked`. On Linux (WSL) the same four commands passed on 2026-12-10, once the owner had installed `libudev-dev`: 384 tests, none failed, on commit `7a270b2`.

| Machine | Tests passed | Failed |
|---|---|---|
| Windows | 367 | 0 |

Six tests are new.

## Deviations from the spec

None.

By the owner on Windows, 2026-12-10, in a game that rumbles: "rumble works on windows".

## Not verified

- Rumble on Linux, through the kernel's force feedback.
- How the repeat of `gilrs`'s `Repeat::For` lines up with the reference's interval timer; the owner's run shows whether it feels right.
