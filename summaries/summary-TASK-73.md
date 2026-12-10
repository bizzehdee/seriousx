# T73 summary: gamepad state in `input`

Spec: [spec-TASK-73](../specs/spec-TASK-73.md). Code finished on 2026-12-10. Commit `246bc27`.

## What was done

- `Gamepads`, `GamepadChange` and `GamepadError` (`crates/input/src/gamepads.rs`): `gilrs` 0.11.2, following the first connected gamepad and the next one when it goes.
- The mapping `state_of`: buttons, analogue triggers, sticks with a 0.2 dead zone per axis rescaled outside it, and View with Menu as Nexus.
- The `gilrs` pin is in the workspace manifest.

## Checks

Run on 2026-12-10 on Windows, each with exit code 0: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --workspace --all-targets --locked`, `cargo test --workspace --locked`. The Linux checks wait for `libudev-dev` in WSL, which `gilrs` needs; the task stays open until they pass.

| Machine | Tests passed | Failed |
|---|---|---|
| Windows | 359 | 0 |

Four tests are new, of the mapping with made-up readings.

## Deviations from the spec

None.

## Not verified

- A real gamepad: none was read. The owner's run shows it.
- The stick Y direction on Linux; on Windows `gilrs` passes on Windows.Gaming.Input's values, where up is positive.
