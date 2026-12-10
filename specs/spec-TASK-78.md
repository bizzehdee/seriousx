# T78: Start-up flow

## Source

- Phase document: [Phase 8](../tasks/task_phase_8.md).
- Features served: [User interface](../docs/features.md#user-interface), [Command-line tool](../docs/features.md#command-line-tool).
- Decision record: [M7 UI structure](../docs/decisions/m7-ui-structure.md): `seriousx` alone opens the UI; one window; the draw thread draws every screen; the `wgpu` paint hook; `egui-winit` without default features.

## Scope

In scope:

- The paint hook in `core` and `renderer-wgpu`, with the delay overlay moved into `app`, looking as it does now.
- `egui-winit` in the workspace, and the window's input reaching `egui` on the draw thread.
- `seriousx` with no subcommand: the window opens, the stored sign-in is checked, and the window shows the console picker's screen when it works and the sign-in screen in every other case.

Out of scope:

- The content of the sign-in screen (T79) and of the console picker (T80). In this task each shows its heading, and the sign-in screen the reason the stored sign-in could not be used.
- A session started from the UI (T80, T81).
- A proportional font: the screens use the system's monospace font, as the overlay does.

## Units of work

1. **Paint hook.** In `core`: `OverPainter`, with `paint(&mut self, target: PaintTarget<'_>) -> Vec<wgpu::CommandBuffer>`, where `PaintTarget` holds the device, the queue, the frame's encoder, its target view and its size in pixels. `Renderer::present` takes the picture and a `&mut dyn OverPainter`; a new `Renderer::redraw(&mut dyn OverPainter)` draws black and the painter; a new `Renderer::target_format()` gives the format a painter must draw in. `Renderer::set_overlay` and `Overlay` go. `renderer-wgpu` loses `OverlayPainter` and `system_font`. Tests: the drawing into a texture target, without a surface, with no picture and with a picture, calls the painter once with the target's size and passes `wgpu` validation. Done when these pass.
2. **UI painter in `app`.** `OverlayPainter` and `system_font` move to `app` as `ui_painter.rs` and `system_font.rs`. `UiPainter` implements `OverPainter`: it paints the `egui` output it was last given, and nothing before the first. The delay overlay becomes a function of `app` that draws the same panel in an `egui` context. `play` draws the overlay through `UiPainter`, and F3 still hides and shows it. Tests: the moved validation test, through `UiPainter`. Done when it passes.
3. **Input.** `egui-winit = "=0.38.0"` with default features off, in the workspace and `app`. The window thread holds an `egui_winit::State` and passes each window event to it; when `egui` wants the event, the window thread sends the gathered `egui::RawInput` to the draw thread over a channel. Keys and the mouse still reach the keyboard and mouse path of T108 in `play`. Done when the workspace builds and the checks of unit 5 pass.
4. **Start-up flow.** `seriousx` with no subcommand runs the UI: the window of `play`, whose draw thread starts with the graphics and the renderer, checks the stored sign-in with `use_stored_sign_in`, and then shows a screen. A pure function gives the screen: the console picker for a stored sign-in that works; the sign-in screen for none, for a rejected one, and for one that could not be used, with the reason in the last two cases. While the check runs, the window shows "Checking the stored sign-in". Each screen is drawn again when the window's size or scale changes or when input reaches it. `seriousx --help` still prints the help, and every subcommand works as before. `docs/features.md` and `docs/architecture.md` (core interfaces, `Renderer`) are updated, each with a revision row. Tests: the screen for each outcome of the check; the command line with no subcommand gives the UI. Done when these pass.
5. **Checks and owner check.** `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` pass. The owner, on Linux: `seriousx` alone opens a window titled "SeriousX" that shows "Checking the stored sign-in" briefly and then the console picker's heading, and keeps it when resized; closing the window ends the program; `seriousx play` still streams, with the overlay and F3 as before. Done when the owner reports each.

## Done when

- The tests of units 1, 2 and 4 pass, with the checks of unit 5.
- The owner's check of unit 5 is reported.
- T78 is ticked.
