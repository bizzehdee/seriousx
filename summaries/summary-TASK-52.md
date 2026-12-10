# T52 summary: window in `app`

Spec: [spec-TASK-52](../specs/spec-TASK-52.md). Finished on 2026-12-10. Commit `07ce1e1`, together with T56.

## What was done

- `seriousx play` (`crates/app/src/play.rs`): a `winit` window titled "SeriousX", 1280 by 720, the GPU set up in the first `resumed` event with a one-thread `tokio` runtime, the selection of T55, and the renderer told the window's size. The test pattern is fed an empty frame every 1/60 second; each picture is drawn on a redraw request.
- `FrameClock` (`frame_clock.rs`): the next frame time, without making up missed frames.
- `PlayError`; `play` ends with the reason and exit code 1.
- The `winit` pin is in the workspace manifest. [Features](../docs/features.md): `seriousx play`, the test-pattern decoder done.

## Checks

Run on 2026-12-10, each with exit code 0: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --workspace --all-targets --locked`, `cargo test --workspace --locked`.

| Machine | Tests passed | Failed |
|---|---|---|
| Windows | 293 | 0 |
| Linux (WSL) | 310 | 0 |

By hand on Windows, 2026-12-10:

- `seriousx play` ends with "only the test pattern plays yet; the live stream is not built. Use --decoder=test-pattern" and exit code 1.
- `seriousx play --decoder=test-pattern --present-mode=immediate --verbose` logged the GPU, the selected pair and "playing", and ran for six seconds without an error until the agent stopped the process by its ID.
- The owner ran `seriousx play --decoder=test-pattern` on the same day and reported: "Bars look right".
- The owner ran `seriousx play --decoder=test-pattern --verbose` in WSL2 on the same day. The log shows the software GPU `llvmpipe` passed over for video decode and then selected without it, the test pattern and `wgpu` selected, the present mode `Mailbox`, and "playing", and the command ended without an error. This is the plain `wgpu` path of T54 on Linux.

## Deviations from the spec

- T52 and T56 are one commit: without `--decoder` the window has nothing to show before the live stream exists.
- The refusal of a named decoder other than the test pattern runs after the selection, so that an unknown name gets the list of names. The spec was changed before the commit.
- With `--decoder=no-such-decoder` the window opens for a moment before the error, because the selection needs the GPU, which needs the window.

## Not verified

- A resize while playing. The owner looked at the window at its first size.
- What the window showed on Linux.
