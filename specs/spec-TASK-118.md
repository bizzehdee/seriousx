# T118: Session progress in the UI

## Source

- Phase document: [Phase 8](../tasks/task_phase_8.md): each stage of a session start (starting, ready, connecting, connected) with how long it took, and the reason when a stage fails, as `seriousx session` and `seriousx record` print them. T121's loading screen may show the stage beneath "Loading".
- Features served: [User interface](../docs/features.md#user-interface).
- The owner's choices, 2026-12-10: beneath "Loading", one line for each stage, the finished ones with how long they took and the current one with its running time; when a start fails, the picker's reason line also gives the failing stage and how long it ran.

## Stages

As the command line prints them, with the window's wait for the first picture after them:

| Stage | Begins | Line while it runs | Line when it is done |
|---|---|---|---|
| Starting | before the session is requested | "Starting the session: 3.2 s" | "Session ready after 12.3 s" |
| Connecting | when the session is ready | "Connecting to the console: 0.6 s" | "Connected after 1.1 s" |
| Connected | when the connection is up | "Waiting for the first picture: 0.4 s" | (the loading screen ends) |

## Units of work

1. **Progress.** A new module `crates/app/src/session_progress.rs`: the start time of each stage reached, the lines above at a given time, and the current stage's line for a failure. Tests: the lines for each point of a start, and the failure line. Done when they pass.
2. **Stages from the session.** `crates/app/src/live_session.rs`: `Stage` (`Starting`, `Connecting`, `Connected`) and `FrameSink::stage`, with a default that does nothing, called by `run_live` as each stage begins. A test with the scripted transport of `crates/app/tests/record.rs`: a sink sees the three stages in order. Done when it passes.
3. **Screen.** `play.rs`: the screen keeps the progress of each session from its start, and the loading screen shows its lines beneath "Loading" (and the console's name). When a session fails before its first picture, the picker's line is the reason followed by the current stage's line in brackets, for example "The session did not become ready in time. (Starting the session: 60.0 s)". To carry it, `screens::Ended::WithReason` holds the reason and an optional stage line, and `Ended` is no longer `Copy`. `seriousx play` shows the same lines, since it draws the same loading screen. Done when the workspace checks pass.
4. **Documents and owner check.** `docs/features.md`, with a revision row. The owner, on Linux: `seriousx` shows the stages with their times while a session starts, and the video follows. Done when the owner reports it. A failed start is checked by the tests only, unless the owner can cause one.

## Done when

- The tests of units 1 and 2 pass, and `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo test --workspace --locked` pass.
- The owner's check of unit 4 is reported.
- T118 is ticked.
