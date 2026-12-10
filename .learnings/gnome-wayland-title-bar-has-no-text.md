# On GNOME Wayland the window's title bar shows no text

Established: 2026-12-10, from the owner's check of T114 and the source of `winit` 0.30.13 and `sctk-adwaita` 0.10.1.

- GNOME on Wayland draws no window frames, so `winit` draws its own (client-side decorations) through `sctk-adwaita`.
- The workspace builds `winit` with `wayland-csd-adwaita-notitle`, chosen in phase 4 ([desk check](../docs/decisions/m4-decode-render-desk-check.md#advisories)) to keep `ttf-parser` (RUSTSEC-2026-0192, unmaintained notice) out of the tree. That feature draws the bar without its text.
- So `Window::set_title` works (GNOME's Alt+Tab and overview show it), but the bar itself stays blank. On X11 and Windows the desktop draws the frame and shows the title.
- Text in the bar needs `wayland-csd-adwaita` (`ab_glyph`, `owned_ttf_parser`, `ttf-parser`; it runs `fc-match` to find the font) or `wayland-csd-adwaita-crossfont`. The owner kept `notitle` on 2026-12-10 (T114).
