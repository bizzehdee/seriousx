# T52: Window in `app`

## Source

- Phase document: [Phase 5](../tasks/task_phase_5.md).
- [Features](../docs/features.md#video-stream), [Test-pattern decoder](../docs/features.md#test-pattern-decoder). [Architecture](../docs/architecture.md#data-path-during-a-stream).
- The owner's decision of 2026-12-10: the window opens with a new subcommand, `seriousx play`.

## Scope

In scope:

- `seriousx play`: opens one window titled "SeriousX" of 1280 by 720 pixels, sets up the GPU through `pipeline` with the window's surface, selects a decoder and a renderer, and shows the decoder's pictures until the window is closed.
- The window reports each resize to the renderer, and its size once after the renderer is selected.
- The test pattern is fed one empty frame every 1/60 second. `seriousx play` needs no sign-in and no console then.
- An error before the first picture (no GPU, no surface, no decoder or renderer) ends `play` with the reason and exit code 1.
- The `winit` pin enters the workspace manifest, as approved.

Out of scope:

- The live stream (T59). Until then `play` refuses every decoder but the test pattern, with a message that says so.
- The overlay (T62). Window modes (T110).

## Design

- The GPU is set up in the window's first `resumed` event, because only then does `winit` give a window. A `tokio` runtime with one thread runs the asynchronous set-up there.
- The event loop waits until the next frame time, so the client does not spin.

## Done when

- Tests: the frame clock gives the next frame time 1/60 second after the last, and does not pile up frames that were missed; `play` without `--decoder` is refused with the reason. A named decoder other than the test pattern is refused after the selection, so that an unknown name still gets the list of names.
- By hand on Windows: `seriousx play --decoder=test-pattern --verbose` logs the GPU and the selected pair, opens the window, and runs until it is closed. The owner looks at the moving bars.
- The checks pass on Windows and on Linux.
