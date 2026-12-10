# T59 summary: live video path

Spec: [spec-TASK-59](../specs/spec-TASK-59.md). Finished on 2026-12-10. Commits `ff0ceac` (the shared session loop) and `334c8c8` (`play`).

## What was done

- `live_session` (`crates/app/src/live_session.rs`): the session loop of `record`, with `FrameSink`, `LiveOptions`, `LiveError<E>` and `Received`. `record` writes frames through a `VideoFile` sink; its options, output, errors and tests are unchanged.
- `play` (`crates/app/src/play.rs`):
  - a stream thread with the GPU set-up, the selection, the decoder, the renderer and the network; the window thread passes the size through a shared value and a stop signal on close, and hides the window while the session stops;
  - `EndGuard` reports the stream thread's end to the window thread, also after a panic;
  - the window's surface is made on the window thread;
  - `Screen`, the sink of `play`: applies a new size, decodes, and presents; a keyframe request from the decoder drops frames until the next keyframe, with one warning;
  - the test pattern is fed on the stream thread by a `tokio` interval that does not make up missed ticks. `FrameClock` is removed.
- `pipeline`: `create_instance`, and `create_graphics(instance, surface)`.
- `play` takes `--console`, `--timeout` and `--config`. `tokio` gains its `sync` feature, for the stop signal.

## Checks

Run on 2026-12-10, each with exit code 0: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --workspace --all-targets --locked`, `cargo test --workspace --locked`.

| Machine | Tests passed | Failed |
|---|---|---|
| Windows | 303 | 0 |
| Linux (WSL) | 320 | 0 |

Four tests are new and four went with the removed code: the three of `FrameClock` and the refusal of a live stream. The ten tests of `record` passed without a change.

By hand on Windows:

- The first run of the test pattern on the stream thread ended at once with "the window gives no surface to draw on: the underlying handle is not available". Candidate: `winit` gives the window's handle only on the window's thread. `winit` 0.30.13's Windows code confirmed it (`raw_window_handle_rwh_06` returns `Unavailable` outside the event loop thread). The surface is now made on the window thread.
- After the fix, the test pattern ran for more than ten minutes without an error; the agent's stop command missed the process at first, and it was then stopped by its process ID.
- `seriousx play --decoder=no-such-decoder` ends with "no decoder is named no-such-decoder; the decoders are: gpu-video, test-pattern".

By the owner on Windows, 2026-12-10: after `seriousx play --verbose` against the owner's console, the owner reported: "It shows the console".

## Deviations from the spec

- The spec placed the new loop tests in tests of their own. They are in `crates/app/tests/record.rs`, beside the scripted transport and the mock service they use.

## Not verified

- That the session was stopped when the window closed: the owner reported the picture only.
- How long the live run lasted, and whether frames were dropped while waiting for a keyframe.
- Ctrl+C ends the process without stopping the session, as for `record`.
- On Linux, the window and the stream thread ran only in the owner's earlier WSL2 run of the test pattern, before this change.
