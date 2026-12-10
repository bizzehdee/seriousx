# T55 summary: backend selection in `pipeline`

Spec: [spec-TASK-55](../specs/spec-TASK-55.md). Finished on 2026-12-10. Commit `cfcbf0c`.

## What was done

- `candidates.rs`: the decoder list (`test-pattern`, override only, feature `test-pattern`) and the renderer list (`wgpu`, feature `renderer-wgpu`). All features are on by default.
- `selection.rs`: `select_decoder`, `select_renderer`, `PassedOver` and `SelectionError`. Each backend passed over and the selected one are logged at `info`. The error when none works lists every reason.

## Checks

Run on 2026-12-10, each with exit code 0: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --workspace --all-targets --locked`, `cargo test --workspace --locked`.

| Machine | Tests passed | Failed |
|---|---|---|
| Windows | 286 | 0 |
| Linux (WSL) | 303 | 0 |

Clippy and the tests of `pipeline` also passed with `--no-default-features`. Five tests are new.

## Deviations from the spec

- The spec's design said `select(gfx, choice)` and `BackendChoice`. The code has `select_decoder` and `select_renderer`: on the `noop` backend no renderer works, so one function for both could not show in a test that the test pattern is taken. The spec's scope list was refined before the code.

## Not verified

- A fallback from one working candidate to the next: each list holds one automatic candidate until T57.
