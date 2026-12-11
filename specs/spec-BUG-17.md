# B17: The window is white at first on Windows

## Source

- Bug: B17 in [Bugs](../tasks/bugs.md). Candidate 1 is confirmed: Windows paints the visible window white until the first frame, about a second while the GPU is set up.

## Behaviour

- On Windows the window is created hidden, and shown when the client has presented its first frame, whichever screen that frame is: the loading screen, a screen of the UI, the test pattern or the video.
- Linux is unchanged. Wayland already shows no window before its first frame, and on X11 a hidden window's presents are not tried, to avoid a driver that waits on a window that is not mapped.
- If the client fails before its first frame, the window is never shown; the error is reported as now.

## Units of work

1. **Show on the first frame.** `crates/app/src/play.rs`: `window_attributes` makes the window hidden on Windows. A new `ToWindow::Show` makes the window thread show the window. `Screen` sends it once, after its first successful present, from each place that presents. Done when the workspace checks pass. No test is added: whether a window shows needs a display, which the tests do not have.
2. **Documents.** The bug entry.

## Done when

- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --workspace --all-targets --locked` and `cargo test --workspace --locked` pass on Windows, and the Linux build is not changed by the `cfg`.
- The owner reports that the window opens on the loading screen with no white.
