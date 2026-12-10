# T62: Latency overlay

## Source

- Phase document: [Phase 5](../tasks/task_phase_5.md).
- [Features](../docs/features.md#latency-overlay). [Architecture](../docs/architecture.md#core-interfaces), rule 4: "Every frame carries both timestamps. The overlay uses them to show the delay per stage. The same measurement compares all backends."
- The owner's decisions of 2026-12-10: `egui` and `egui-wgpu` 0.38.0 are approved; the overlay's font is a font of the operating system, not a bundled one.

## Scope

In scope:

- `DelayMeter` in `pipeline`: for each shown frame it takes the time the frame's last packet arrived, the time the decoder finished and the time the renderer handed the picture to the display. Once a second it gives the mean and the largest delay of each stage (decode, present, and the two together) and the frames per second.
- `Overlay` in `core`, and `Renderer::set_overlay`: the lines to draw over the video, and the window's scale. No lines: no overlay.
- `renderer-wgpu` draws the lines with `egui` in the window's top left corner, on a dark panel, after the video.
- The font: the first monospace font that the system has.
  - Windows: `Fonts` under the folder in `WINDIR`: Consolas, Lucida Console, Courier New.
  - Linux: `fonts/` under each folder of `XDG_DATA_DIRS` (`/usr/local/share:/usr/share` when unset, as the XDG Base Directory specification says): DejaVu Sans Mono and Liberation Mono, at the paths that Debian, Ubuntu, Fedora and Arch use.
  - Without one, the overlay is off and a warning says so. `play` goes on.
- `play`: the overlay is shown from the start; F3 hides and shows it. The scale follows the window's.

Out of scope:

- The network delay before the last packet arrived: the console's clock is not known.
- The key binding settings (T112).

## Done when

- Tests: the meter's figures for known times, its summary once a second and none before, and the overlay's lines; the font's candidate paths for given environment values; the overlay drawing on the `noop` backend passes `wgpu`'s validation.
- By hand on Windows: `seriousx play --decoder=test-pattern` shows the overlay over the bars.
- By the owner: the overlay over the console's video, and F3.
- The checks pass on Windows and on Linux.
