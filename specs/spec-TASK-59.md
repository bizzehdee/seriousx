# T59: Live video path

## Source

- Phase document: [Phase 5](../tasks/task_phase_5.md).
- [Features](../docs/features.md#video-stream). [Architecture](../docs/architecture.md#data-path-during-a-stream): steps 1 to 4 run without a queue between them.

## Scope

In scope:

- `seriousx play` without `--decoder=test-pattern` signs in with the stored sign-in, starts a session on a console, connects, and shows each video frame in the window as it arrives. Closing the window ends the session and stops it.
- New options of `play`, as for `record`: `--console`, `--timeout` and `--config`.
- The session loop of `record` (console choice, session start, connection, handshake, keepalive, keyframe requests every 5 seconds, session stop) moves to a module of its own, `live_session`, which both subcommands use. Each frame goes to a `FrameSink`: `record` writes it to the file, `play` decodes and presents it. `record`'s behaviour, output and errors stay as they are.
- A stream thread holds the GPU set-up, the decoder, the renderer and the network. The window thread handles only window events: it passes each new size through a shared value and asks the stream thread to stop when the window closes. The test pattern runs on the same thread, fed at 60 frames per second.
- A decoder error that asks for a keyframe is logged once and the frame is dropped; the next periodic keyframe heals the picture. Recovery with an immediate keyframe request is T61.
- `tokio`'s feature `sync`, for the stop signal.

Out of scope:

- Recovery (T61). The overlay (T62). Ctrl+C, which ends the process without stopping the session, as for `record`.
- The console messages: `play` does not capture them.

## Design

- `FrameSink` is a new abstraction. It is needed now: two implementations exist, the file of `record` and the screen of `play`, and the session loop is otherwise the same code twice.
- Presenting from a thread other than the window's works with `wgpu` on Windows and on Linux. It would not on macOS, which is out of scope.
- If the stream thread panics, a guard tells the window thread, so that the window does not stay open with nothing behind it.

## Done when

- The tests of `record` pass unchanged.
- New tests with the scripted transport of `record`'s tests: a session whose frames go to a sink that records them; the loop ends when the stop signal fires, and stops the session.
- By hand on Windows: `seriousx play --decoder=test-pattern` still shows the bars.
- By the owner on Windows: `seriousx play --verbose` shows the console's screen and stops the session when the window closes.
- The checks pass on Windows and on Linux.
