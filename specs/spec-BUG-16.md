# B16: The window's screens are slow to react

## Source

- Bug: B16 in [Bugs](../tasks/bugs.md). Candidate 1 is confirmed: the owner reported that a dropdown's list shows as soon as the mouse moves after the click.
- egui 0.38: `FullOutput::viewport_output[ROOT].repaint_delay` asks the integration to draw again after that delay; zero means at once, and `Duration::MAX` means no request.

## Behaviour

- After each frame of the screens, the client draws again when egui asks for it, after the delay egui gives, without waiting for an input.
- The delay is at least one frame at 60 frames per second (16 ms), so that a widget that asks for a frame every frame, such as the spinner of the loading screen, draws at most 60 frames per second and does not keep a CPU core busy.
- Unchanged: the frames of a session, drawn as video arrives; the redraws the loop already makes for the sign-in code, the spinner and a controller button's press.

## Units of work

1. **Request.** `crates/app/src/ui_draw.rs`: `UiDraw::run` keeps the time of the next frame that egui asks for, from the root viewport's `repaint_delay`, with the 16 ms floor, and gives it to the caller. Tests, with the GPU-free test device: a frame whose UI asks for a repaint gives a time within 16 ms; a frame that asks nothing gives none; a frame whose UI asks for a repaint after 1 second gives a time about 1 second away.
2. **Loop.** `crates/app/src/play.rs`: the screens loop waits for that time as well as for its other events, and draws again when it comes.
3. **Documents.** The bug entry.

## Done when

- The tests pass, and `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --workspace --all-targets --locked` and `cargo test --workspace --locked` pass on Windows.
- The owner reports that dropdowns and buttons react at once.
