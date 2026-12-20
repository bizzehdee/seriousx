# A new egui area draws nothing on its first frame

Established: 2026-12-13, while testing the stream bar's Settings button (T163).

- In `egui` 0.38, an `egui::Area` shown for the first time is laid out but not drawn: its first frame is a sizing pass, and its texts appear in the output's shapes from the next frame.
- Evidence: `the_bar_stays_while_the_settings_window_is_open` in `crates/app/src/stream_bar.rs` shows the bar from its first call (the settings window keeps it shown), and found no "End session" text in the first frame's shapes; with one frame before the one read, it found it.
- So a headless test that reads texts or positions from an area, such as the stream bar or the settings window in a session, runs one frame before the frame it reads. The picker's tests already read the second frame for widget sizes (`text_positions` in `crates/app/src/screens.rs`).
- A centred area moves when its contents change width. Found on 2026-12-20 with the stream bar's volume slider (#215): after a press at the slider's left end, the value's text narrowed from "100" to "11", the centred bar shifted, and the release frame, with the pointer still at the press point, set the volume to 5. A test that presses and releases at one point on a centred area reads only what the release cannot change. Also, a `Slider` with a suffix draws its value and the suffix as two texts ("100" and " %").
