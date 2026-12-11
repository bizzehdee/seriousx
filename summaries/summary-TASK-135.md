# T135: A notice of the window mode after each switch

## Spec

[spec-TASK-135](../specs/spec-TASK-135.md)

## Work carried out

1. **Notice.** `crates/app/src/mode_notice.rs`: `ModeNotice` keeps the mode last seen and since when its notice shows; `update` starts the notice on a change but not on the first mode seen; `current` gives the text and the time left; `show` draws a panel at the top centre, not interactable, and asks the UI for a frame when the notice ends. `Screen::run_ui` in `play.rs` takes the mode from `WindowState` and draws the notice after each screen, the loading screen and the video.
2. **Names.** `WindowMode::label` gives "Windowed", "Fill the screen" and "Exclusive full screen", which the settings window now also uses.
3. **Tests.** No notice at the start; a switch shows the new mode's name for 2 seconds, with the time left; a second switch replaces the notice and restarts it.
4. **Documents.** The Window modes section of `docs/features.md`.

## Deviations from the spec

None.

## Verification

- On Windows: 598 tests passed, none failed; in WSL: 626 tests passed, none failed; `cargo fmt`, `cargo clippy` with warnings as errors, and the build pass on both.

## Not verified

- The notice on the screen after F11 and after a saved mode, on a screen and over the video: the owner's check.

## Follow-up

None.
