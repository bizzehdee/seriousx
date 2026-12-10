# T78: Start-up flow

## Spec

[spec-TASK-78](../specs/spec-TASK-78.md)

## Work carried out

1. **Paint hook.** `core` has `OverPainter`, `PaintTarget` and `NoPainter`. `Renderer::present` takes a painter, `Renderer::redraw` draws black and the painter, and `Renderer::target_format` gives the painter's format. `Renderer::set_overlay` and `Overlay` are gone. In `renderer-wgpu`, one function, `draw_frame`, records the picture (or black) and then the painter, and `Nv12Painter::clear` draws black alone. `renderer-wgpu` no longer depends on `egui`.
2. **UI painter.** `app` has `ui_painter.rs` (moved from the overlay painter), which paints any `egui` output and keeps texture updates until they are painted; `ui_draw.rs`, the context with the system font, the window's input and the painter; `delay_overlay.rs`, the overlay's panel as before; and `system_font.rs`, moved unchanged.
3. **Input.** `egui-winit` 0.38.0 is in the workspace with default features off. The window thread passes each event to `egui_winit::State` and sends the input to the draw thread when `egui` asks for a repaint, after the window's size and scale are stored. The draw thread passes the window's scale to `egui` as the viewport's native scale, so pointer positions are right on a scaled screen.
4. **Start-up flow.** `seriousx` with no subcommand calls `play::open_ui`: the window of `play` in a new mode, whose draw thread selects the decoder and the renderer, shows "Checking the stored sign-in", runs `use_stored_sign_in` and then shows the screen that `screens::first_screen` gives. A screen is drawn again on each input. `play` draws the overlay through the UI painter. `docs/features.md` and `docs/architecture.md` are updated, each with a revision row.

## Deviations from the spec

- `egui` 0.38 runs a frame through `Context::run_ui`, which gives a root `Ui`; the screens and the overlay take `&mut egui::Ui`, not a context.
- With no system font, the log now says that the UI's text cannot be read. Before, the overlay was left off.
- The log line "playing" now reads "decoder and renderer selected", as the UI uses it too, and the draw thread is named "seriousx draw" in place of "seriousx stream".
- `app` gains `seriousx-core` with `test-support` as a development dependency, for the moved overlay test.
- The renderer's test covers `draw_frame`, which `present` and `redraw` both use, because a renderer needs a window's surface.
- The owner did not see "Checking the stored sign-in": the check ends too fast to see it. The sign-in screen was not checked by the owner; its choice is covered by tests.

## Verification

- `cargo fmt --all --check` and `cargo clippy --workspace --all-targets --locked -- -D warnings` pass.
- `cargo test --workspace --locked`: 436 passed, 0 failed, 4 ignored (431 before; 5 new, and the overlay test moved).
- `cargo tree` shows `epaint` without `default_fonts`, so no font is compiled in.
- The owner, on Linux: `seriousx` alone showed the console picker's heading, kept it when resized, and ended when the window closed; the log said the stored sign-in works. `seriousx play` worked as before: video, audio, the overlay, F3 and the controller. Neither log had a warning; both were deleted.

## Follow-up

None. T79 and T80 fill the two screens.
