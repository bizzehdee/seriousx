# Where each desktop takes the program's icon from

Established: 2026-12-11, from B28: the source of `winit` 0.30.13, the built program read back on Windows, and the owner's check on Windows.

- **Windows.** A window shows Windows' default icon unless it is given one: the program's embedded icon is not used for the window. The client sets both the small and the taskbar icon (`with_window_icon`, `with_taskbar_icon`) from its own icon resource (`Icon::from_resource`). Explorer, shortcuts and a pinned taskbar button use the program's first icon resource.
- **The resource needs no resource compiler.** MSVC's linker takes a compiled `.res` file as an input, so `crates/app/build.rs` writes one itself and passes it with `cargo::rustc-link-arg-bins`. A GNU target's linker does not take it; the build warns and embeds nothing there.
- **Wayland.** `winit` 0.30.13 drops a window's icon (`set_window_icon` is empty in `src/platform_impl/linux/wayland/window/mod.rs`). GNOME finds the icon through an installed desktop file named after the window's application ID, so a build run without installing a package shows the default icon there.
- **X11.** The window's own icon (`_NET_WM_ICON`) is shown; a desktop file whose `StartupWMClass` matches the window class takes precedence on GNOME.
- The application ID, the desktop file's name, its `Icon=` and its `StartupWMClass=` must stay the same string, `com.bizzeh.seriousx`; a test in `play.rs` checks the desktop file against the ID.
