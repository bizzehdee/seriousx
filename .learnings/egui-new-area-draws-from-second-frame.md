# A new egui area draws nothing on its first frame

Established: 2026-12-13, while testing the stream bar's Settings button (T163).

- In `egui` 0.38, an `egui::Area` shown for the first time is laid out but not drawn: its first frame is a sizing pass, and its texts appear in the output's shapes from the next frame.
- Evidence: `the_bar_stays_while_the_settings_window_is_open` in `crates/app/src/stream_bar.rs` shows the bar from its first call (the settings window keeps it shown), and found no "End session" text in the first frame's shapes; with one frame before the one read, it found it.
- So a headless test that reads texts or positions from an area, such as the stream bar or the settings window in a session, runs one frame before the frame it reads. The picker's tests already read the second frame for widget sizes (`text_positions` in `crates/app/src/screens.rs`).
