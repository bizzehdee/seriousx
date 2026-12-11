# B16: The window's screens are slow to react

## Spec

[spec-BUG-16](../specs/spec-BUG-16.md)

## Work carried out

1. **Request.** `crates/app/src/ui_draw.rs`: `UiDraw::run` keeps the time of the frame egui asks for, from the root viewport's `repaint_delay`, at least `UI_FRAME` (16 ms) away; `Duration::MAX`, egui's "no request", gives no time, as `Instant::checked_add` fails on it. `repaint_at` gives the time. Three tests, with the GPU-free test device: a frame that asks nothing gives no time once egui's first frames have settled; a repaint at once comes one frame later; a repaint after 1 second comes after its delay.
2. **Loop.** `crates/app/src/play.rs`: the screens loop also waits for that time (`repaint_due`) and draws again when it comes.
3. **Documents.** The bug entry.

## Deviations from the spec

- The tests run frames until egui stops asking for one by itself, as it does while it lays out its first frames, before they check a frame. The spec did not name this step.

## Verification

- The owner reported on 2026-12-11 that dropdowns and buttons react at once.
- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --workspace --all-targets --locked` and `cargo test --workspace --locked` pass on Windows: 571 tests passed, none failed.

## Not verified

- The Linux checks: not run for this change, which has no platform-specific code.
- The CPU use on the loading screen of the screens loop, where the spinner now draws up to 60 frames per second instead of 30.

## Follow-up

None.
