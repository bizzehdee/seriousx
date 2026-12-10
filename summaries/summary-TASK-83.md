# T83: The name in the window

## Spec

[spec-TASK-83](../specs/spec-TASK-83.md)

## Work carried out

1. **Attributes.** `crates/app/src/play.rs`: `window_attributes()` gives the title "SeriousX", the size, and on Linux the application name through `winit`'s `with_name`, with `APPLICATION_ID` "SeriousX" (the Wayland application ID and the X11 class) and `PROGRAM_NAME` "seriousx" (the X11 instance). `PlayWindow::open` uses it. One test: the title is "SeriousX".
2. **Documents.** `docs/features.md`, with a revision row.

## Deviations from the spec

- The owner's check found no visible difference: on GNOME 50 on Wayland, Alt+Tab named the window "SeriousX" both before the change and after it. Before the change the window had no application name, so GNOME took the name from elsewhere, probably the title; that is not checked. The owner chose to keep the application name, for a desktop file added later and for other desktops.
- That the window now carries the application ID is not observed: no tool here showed the ID of a Wayland window. The top bar's name was not reported.
- The Windows build, where the application name is compiled out, was not built: only the Linux target is installed.

## Verification

- `cargo fmt --all --check` and `cargo clippy --workspace --all-targets --locked -- -D warnings` pass.
- `cargo test --workspace --locked`: 468 passed, 0 failed, 4 ignored (467 before; 1 new).
- The owner, on Linux: Alt+Tab shows "SeriousX" with the build before the change and with the build after it.

## Follow-up

None.
