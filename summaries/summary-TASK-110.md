# T110: Window modes

## Spec

[spec-TASK-110](../specs/spec-TASK-110.md)

## Work carried out

1. **Modes.** New `crates/app/src/window_mode.rs`: `WindowMode` (windowed, fill screen, exclusive), the next mode with or without exclusive, the mode used where exclusive is not offered, the state file's text both ways (read with `toml`, written as one line), and the choice of the monitor's current video mode (its size and refresh rate, with the most bits per pixel). `ModeSwitch` applies the remembered mode when the window opens and the next one on F11, saves it, and offers exclusive except on Wayland (`ActiveEventLoopExtWayland::is_wayland`). Exclusive without a matching video mode or monitor fills the screen, with a note in the log.
2. **State file.** `crates/app/src/user_dirs.rs`: `user_state_dir` (`XDG_STATE_HOME`, else `~/.local/state`; `%LOCALAPPDATA%` on Windows). `window_mode.rs`: `load` and `save` of `seriousx/window.toml`, saved through a temporary file renamed over it, in a folder made for the user only on Unix.
3. **Window.** `play.rs`: `PlayWindow` keeps the `ModeSwitch`, applies the remembered mode once the window is open, and handles F11 (not on a repeat) beside F3.
4. **Documents.** `docs/features.md` and the phase document (its open question on exclusive full screen closed), each with a revision row.

## Deviations from the spec

- Exclusive full screen is unverified: it is not offered on the owner's Wayland session, and the owner chose to close the task without the XWayland or Windows check. Only its video mode choice is tested.
- Opening in the remembered mode at the next start is not confirmed by a second run: the log shows the changes and the state file held `mode = "fill_screen"` with its folder at mode 0700, but the agent saw no second start.
- F11 does nothing while the recording's name field has the keyboard: the window thread holds back key presses then (T117), F11 among them.

## Verification

- `cargo fmt --all --check` and `cargo clippy --workspace --all-targets --locked -- -D warnings` pass.
- `cargo test --workspace --locked`: 513 passed, 0 failed, 4 ignored (501 before; 12 new).
- The owner, on GNOME (Wayland), reported that it works well. The log of the run shows five changes between windowed and fill screen, none to exclusive, and no warning or error.

## Follow-up

- Exclusive full screen on X11 or Windows, unchecked.
