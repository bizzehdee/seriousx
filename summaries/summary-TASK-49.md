# T49 summary: error types in `core`

Spec: [spec-TASK-49](../specs/spec-TASK-49.md). Finished on 2026-12-10. Commit `d53175c`.

## What was done

- `DecodeError` (`crates/core/src/decode_error.rs`): `KeyframeRequired` and `Failed`, and `keyframe_required`.
- `RenderError` (`render_error.rs`): `GpuFrameNotAccepted` and `Failed`.
- `Unsupported` (`unsupported.rs`): the reason, as text.

## Checks

Run on 2026-12-10, each with exit code 0: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --workspace --all-targets --locked`, `cargo test --workspace --locked`.

| Machine | State | Tests passed | Failed |
|---|---|---|---|
| Windows | This task's commit | 255 | 0 |
| Linux (WSL) | Commit `6873843`, which also holds T50 and T51 | 286 | 0 |

Four tests are new. The Linux checks were not run on this task's commit alone.

## Deviations from the spec

None.

## Not verified

- That two kinds of each error are enough. The decoder of T57 and the renderer of T53 are the first real users.
