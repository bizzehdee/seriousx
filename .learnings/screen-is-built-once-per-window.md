# The screen is built once per window, not per session

Established: 2026-12-13, while diagnosing bug #195.

- `Screen::new` in `crates/app/src/play.rs` runs once, from `Stream::run`, when the window opens. Every session started from the UI uses that same `Screen`, so whatever `Screen::new` reads from the `PlayOptions` stays fixed until SeriousX starts again.
- In `run_screens`, a save from the settings window updates the options through `apply_settings`. Only what `stream_console` reads, once per session, sees the change: the receive buffer, the audio catch-up, the input device and the button maps.
- Evidence: the scaling filter was read only by `Screen::new`. A filter saved from the picker therefore never reached the renderer, while `docs/features.md` said it applied from the next session (#195).
- So a setting that applies from the next session must be read in `stream_console`, or passed on to the screen's parts there, as `ready_renderer` now does for the scaling filter. A setting that only `Screen::new` reads applies from the next start.
