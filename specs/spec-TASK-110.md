# T110: Window modes

## Source

- Phase document: [Phase 8](../tasks/task_phase_8.md): windowed, and a borderless window that fills the screen; F11 switches between them. Its open question, whether exclusive full screen is a third mode, is the owner's.
- Features served: [User interface](../docs/features.md#user-interface), "The stream window runs windowed, or as a borderless window that fills the screen."
- The owner's choices, 2026-12-10: exclusive full screen is a third mode; the window opens in the last mode used, remembered; F11 works on every screen of the window and in `seriousx play`. Since `winit` 0.30.13 ignores exclusive full screen on Wayland (`platform_impl/linux/wayland/window/mod.rs`: "`Fullscreen::Exclusive` is ignored on Wayland"), F11 skips that mode on Wayland, and a remembered exclusive mode opens as the filled screen there. The mode is kept in a state file of the client's own; `seriousx.toml` is never written.

## Behaviour

- Modes: windowed (1280×720 as today, with the desktop's frame), fill screen (`Fullscreen::Borderless` on the window's monitor), exclusive (`Fullscreen::Exclusive` at the monitor's current resolution and refresh rate).
- F11 goes windowed → fill screen → exclusive → windowed; on Wayland, windowed ↔ fill screen. A held F11 that repeats does nothing. F11 is never sent to the console, as today.
- Exclusive mode uses the monitor's video mode with the monitor's current size and refresh rate, with the most bits per pixel. When no such mode is listed, or the window has no monitor, it fills the screen instead, with a note in the log.
- The window opens windowed and then takes the remembered mode on its monitor.
- The state file: `window.toml` in `$XDG_STATE_HOME/seriousx`, else `$HOME/.local/state/seriousx` on Unix, and `%LOCALAPPDATA%\seriousx` on Windows, holding `mode = "windowed"`, `"fill_screen"` or `"exclusive"`. It is written at each F11 change, through a temporary file renamed over it; the folder is made for the user only on Unix. A missing file gives windowed; a file that cannot be read or holds anything else gives windowed with a note in the log; a write that fails is a warning, and the mode still changes.
- A mode changed by the desktop rather than by F11 (for example by a window manager's own key) is not followed: F11 goes on from the mode the client last set.

## Units of work

1. **Modes.** New `crates/app/src/window_mode.rs`: `WindowMode`, the next mode with or without exclusive, the state file's text both ways, and the choice of a video mode from a list of sizes, refresh rates and bit depths. Tests: the cycle with and without exclusive; the text of each mode and refusal of other text; the video mode choice and no choice. Done when they pass.
2. **State file.** `crates/app/src/user_dirs.rs`: `user_state_dir`, with tests with the environment injected. `window_mode.rs`: loading and saving the file at a given path, with tests in a temporary folder (a missing file, an invalid file, a save then a load, no file left over from the temporary one). Done when they pass.
3. **Window.** `play.rs`: the window takes the remembered mode once open, and F11 in the window thread applies the next mode and saves it. Done when the workspace checks pass.
4. **Documents and owner check.** `docs/features.md`, with a revision row; the phase document's open question about exclusive full screen closed, with a revision row. The owner, on Linux: on GNOME (Wayland), F11 switches between windowed and filling the screen on the sign-in, picker and stream screens, and the next start opens in the last mode; through XWayland (`WAYLAND_DISPLAY=` unset), F11 also reaches exclusive. Exclusive on Windows is unverified unless the owner checks it. Done when the owner reports it.

## Done when

- The tests of units 1 and 2 pass, and `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo test --workspace --locked` pass.
- The owner's check of unit 4 is reported.
- T110 is ticked.
