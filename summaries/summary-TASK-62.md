# T62 summary: latency overlay

Spec: [spec-TASK-62](../specs/spec-TASK-62.md). Code finished on 2026-12-10. Commit `a08bff7`. The owner has not seen the overlay yet, so the task is not ticked.

## What was done

- `core`: `Overlay` (lines and scale) and `Renderer::set_overlay`.
- `pipeline`: `DelayMeter`, `DelaySummary` and `StageDelay` (`delay_meter.rs`). Once a second, the mean and largest delay of decode (last packet to picture), present (picture to hand-over to the display) and the two together, and the frames per second; the lines of the overlay.
- `renderer-wgpu`:
  - `OverlayPainter` (`overlay_painter.rs`): the lines in an `egui` area at the top left, white monospace text on a dark panel, drawn after the video in a second pass that keeps the picture.
  - `system_font` (`system_font.rs`): the first readable file of Consolas, Lucida Console and Courier New under `WINDIR\Fonts`, or of DejaVu Sans Mono and Liberation Mono under the `fonts` folder of each `XDG_DATA_DIRS` folder (`/usr/local/share/:/usr/share/` when unset). Files over 16 MB are not read. Without a font the overlay is off, with a warning.
- `play`: `WindowState` carries the size, the scale and whether the overlay is shown to the stream thread. F3 toggles the overlay; it is shown at the start.
- `egui` and `egui-wgpu` 0.38.0 entered the workspace manifest, as approved; `egui-winit` is not needed yet.

## Checks

Run on 2026-12-10, each with exit code 0: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --workspace --all-targets --locked`, `cargo test --workspace --locked`.

| Machine | Tests passed | Failed |
|---|---|---|
| Windows | 322 | 0 |
| Linux (WSL) | 339 | 0 |

Ten tests are new: four of the meter, five of the font search, one of the overlay drawing on the `noop` backend.

The overlay test first failed: `egui` 0.38 asserts that every texture update of a frame is taken out of its output, and the painter only read them. Candidate: `TexturesDelta`'s `Drop` check. `epaint`'s source confirmed it; the painter now drains both lists.

By hand on Windows: `seriousx play --decoder=test-pattern --verbose` ran for six seconds under `timeout`, logged "overlay font found" with Consolas, and no error. In WSL, `/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf` exists, the first Linux candidate.

## Deviations from the spec

- None in scope. The test that no lines record nothing was written and removed again: the painter's result cannot tell an empty overlay from one without buffer updates.

## Not verified

- What the overlay looks like, and F3. The agent cannot see the screen.
- The Fedora and Arch font paths: they come from those systems' package layouts as the agent knows them, not from a machine.
- The "present" stage ends when the renderer hands the picture over; when the display shows it is not measured.
