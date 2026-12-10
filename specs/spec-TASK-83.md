# T83: The name in the window

## Source

- Phase document: [Phase 8](../tasks/task_phase_8.md): the name "SeriousX" in the title of every window.
- Features served: [User interface](../docs/features.md#user-interface).
- The owner's choice, 2026-12-10: besides the title, the window gets the application name "SeriousX" on Linux, so that the desktop can name it.

## Background

T83 was drafted before the window existed. The window, the only one so far, has been titled "SeriousX" since `seriousx play` was added (`WINDOW_TITLE` in `crates/app/src/play.rs`). No application name is set: `winit` 0.30.13 sets one with `with_name(general, instance)`, which is the Wayland application ID (`general`) and the X11 window class (`instance`, `general`). Both of `winit`'s extension traits set the same field.

## Scope

In scope:

- The window's attributes in one function: the title "SeriousX", and on Linux the application name, with `general` "SeriousX" and `instance` "seriousx", the program's name.

Out of scope:

- A desktop file and an icon (packaging). A desktop file added later is named after the application ID, `SeriousX.desktop`.
- The running game's name in the title (T113, T114), and the settings window (T111), which take the name from the same place when built.

## Units of work

1. **Attributes.** In `crates/app/src/play.rs`: `window_attributes()` gives the title, the size and, on Linux, the application name; `PlayWindow::open` uses it. Test: the attributes' title is "SeriousX". Done when it passes.
2. **Documents and owner check.** `docs/features.md`, with a revision row. The owner, on Linux (GNOME on Wayland): what Alt+Tab and the top bar name the window before the change and after it. Done when the owner reports both.

## Done when

- The test of unit 1 passes, and `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo test --workspace --locked` pass.
- The owner's check of unit 2 is reported.
- T83 is ticked.
