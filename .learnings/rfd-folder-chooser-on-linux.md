# rfd's folder chooser on Linux goes through the portal, loaded at run time

Established: 2026-12-10, from the source of `rfd` 0.18.0 and the owner's check of T111 on GNOME (Wayland).

- With the `xdg-portal` feature, `rfd` asks `org.freedesktop.portal.FileChooser` over D-Bus through `libdbus-1.so`, which it opens with `dlopen` at run time. The build needs no D-Bus library; a machine without `libdbus-1.so` logs "Can't connect to a portal" and gets no chooser.
- With no portal answering, it runs `zenity` instead, if it is installed.
- `set_parent` with the `wayland` feature exports the window's surface through `zxdg_exporter_v2`, so that the portal opens the chooser over the client's window. Without a parent the chooser is a free window.
- `AsyncFileDialog::pick_folder` runs the chooser on a thread of its own (on Windows too), so awaiting it in a `tokio::select!` keeps the window drawing. The blocking `FileDialog` would stop the draw thread while the chooser is open.
- The folder comes back as a `PathBuf`, which need not be text; `seriousx.toml` stores text, so the settings screen refuses a name that is not UTF-8.
