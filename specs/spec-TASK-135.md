# T135: A notice of the window mode after each switch

## Source

- Phase document: [Phase 10](../tasks/task_phase_10.md). The owner asked on 2026-12-11 for a notice that names the window mode after each switch.

## Behaviour

- After the window mode changes, by its key (F11 by default) or by "Save" in the settings window, a notice names the mode now in use, with the names the settings window uses: "Windowed", "Fill the screen" or "Exclusive full screen". The window's start in its remembered mode shows no notice.
- The notice is a small panel at the top centre of the window, over any screen, the loading screen and the video, clear of the delay overlay (top left) and the recording badge (top right). It shows for 2 seconds and is not interactable; another switch in that time replaces it and starts its 2 seconds again. It is drawn by the UI on the draw thread, so nothing reaches the console.
- The draw thread sees the switch through the mode the window thread already keeps in `WindowState`. While the notice shows, the UI asks for its next frame at the notice's end, so that it goes away on a screen that is otherwise still (the repaint requests of B16).
- The mode names move to `WindowMode::label`, which the settings window also uses.

## Units of work

1. **Notice.** A module `mode_notice.rs`: the state (the mode last seen, and since when the notice shows) and the drawing; the call in `Screen::run_ui`. Tests: no notice at the start; a change shows the new mode's name; the notice ends after 2 seconds; a second change restarts it.
2. **Documents.** The Window modes section of `docs/features.md`.

## Done when

- The checks pass on Windows and Linux.
- Unverified until the owner runs it: the notice after F11 and after a saved mode, on a screen and over the video.
