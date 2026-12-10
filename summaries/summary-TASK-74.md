# T74 summary: input packet encoding

Spec: [spec-TASK-74](../specs/spec-TASK-74.md). Finished on 2026-12-10. Commit `b6a698c`.

## What was done

- `GamepadState` and `Button` (`crates/input/src/gamepad_state.rs`), and `InputPacketWriter` (`input_packet.rs`): the reference's gamepad report, with the sequence from 1 and the milliseconds since the session's start.
- `NOTICE` entry 19.

## Checks

Run on 2026-12-10 on Windows, each with exit code 0: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --workspace --all-targets --locked`, `cargo test --workspace --locked`. On Linux (WSL) the same four commands passed on 2026-12-10, once the owner had installed `libudev-dev`: 384 tests, none failed, on commit `7a270b2`.

| Machine | Tests passed | Failed |
|---|---|---|
| Windows | 355 | 0 |

Six tests are new. The layout test's bytes were worked out by hand from `packet.ts`.

By the owner on Windows, 2026-12-10, after `seriousx play` with a controller connected to the PC: "Controller works".

## Deviations from the spec

None.

## Not verified

