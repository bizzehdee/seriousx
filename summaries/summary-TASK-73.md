# T73 summary: gamepad state in `input`

Spec: [spec-TASK-73](../specs/spec-TASK-73.md). Finished on 2026-12-10. Commit `246bc27`.

## What was done

- `Gamepads`, `GamepadChange` and `GamepadError` (`crates/input/src/gamepads.rs`): `gilrs` 0.11.2, following the first connected gamepad and the next one when it goes.
- The mapping `state_of`: buttons, analogue triggers, sticks with a 0.2 dead zone per axis rescaled outside it, and View with Menu as Nexus.
- The `gilrs` pin is in the workspace manifest.

## Checks

Run on 2026-12-10 on Windows, each with exit code 0: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --workspace --all-targets --locked`, `cargo test --workspace --locked`. On Linux (WSL) the same four commands passed on 2026-12-10, once the owner had installed `libudev-dev`: 384 tests, none failed, on commit `7a270b2`.

| Machine | Tests passed | Failed |
|---|---|---|
| Windows | 359 | 0 |

Four tests are new, of the mapping with made-up readings.

By the owner on Windows, 2026-12-10, after `seriousx play` with a controller connected to the PC: "Controller works".

## Deviations from the spec

None.

## Not verified

- The stick Y direction: the owner reported that the controller works, not each axis; on Linux it is not checked.
