# T75 summary: input send

Spec: [spec-TASK-75](../specs/spec-TASK-75.md). Code finished on 2026-12-10. Commit `6f2e40b`.

## What was done

- `GamepadLink` (`crates/app/src/gamepad_link.rs`): announces the gamepad as index 0 on the control channel, withdraws it when it goes, and sends the newest state on the input channel, once the handshake is complete.
- `live_session`: `run_live` takes the gamepad's channel; changes are taken in the loop's `select!` and flushed after each event. Its inner loop takes the client, session and options as one `Call`, to stay within clippy's argument limit.
- `play`: a gamepad thread reads `gilrs` and sends the changes.
- `transport`: `gamepad_changed` is public.

## Checks

Run on 2026-12-10 on Windows, each with exit code 0: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --workspace --all-targets --locked`, `cargo test --workspace --locked`. The Linux checks wait for `libudev-dev` in WSL, which `gilrs` needs; the task stays open until they pass.

| Machine | Tests passed | Failed |
|---|---|---|
| Windows | 361 | 0 |

Two tests are new. The tests of `record` that use `run_live` pass no gamepad.

## Deviations from the spec

None.

## Not verified

- The console's answer to the gamepad: the owner's run. If the console ignores input without frame metadata, the client adds it, as the owner decided.
- Whether Windows.Gaming.Input gives input while the window is not in front.
