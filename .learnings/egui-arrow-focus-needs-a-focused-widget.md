# egui moves focus with the arrow keys only from a focused widget

Established: 2026-12-20 (#209), from egui 0.38's `memory/mod.rs` (`Focus::begin_pass` and `end_pass`) and a headless test in `crates/app/src/ui_pad.rs`.

egui turns an arrow key without modifiers into a focus direction, and at the end of the pass moves the focus to the nearest widget in that direction from the focused one. With nothing focused there is no widget to start from, so an arrow key does nothing. Tab, with nothing focused, focuses the first widget. A focused button or checkbox is clicked by Enter or Space. Escape clears the focus.

So the controller's first direction is sent as Tab when nothing has focus (`ui_pad::events`), and the later ones as arrow keys. Each key is sent as a press and its release, so that egui does not keep it held.

In a headless test, a popup opened with `Popup::open_id` stays open in egui's memory until something closes it; a real drop-down closes itself on Escape. Close it in the test as egui would.
