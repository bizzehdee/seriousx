# BUG-28: The window, the taskbar and the program show the system's default icon, not the logo

## Source

[B28](../tasks/bugs.md). The owner's choices on 2026-12-11: on Windows, the window's icons and an icon embedded in `seriousx.exe`; on Linux, the application ID `com.bizzeh.seriousx`, the Flatpak's ID, in place of `SeriousX`.

## Behaviour

- **The pixels.** The client draws the logo into RGBA pixels with its own code, from the shapes of [logo.md](../docs/design/logo.md): no image file and no new crate. Each pixel's colour is the average of a grid of samples inside it, so the edges are smooth.
- **Windows, the program.** A build script writes an icon resource with the logo at 16, 20, 24, 32, 40, 48, 64 and 256 pixels, and links it into `seriousx.exe` (MSVC's linker takes a `.res` file). Explorer, the Start menu shortcut and a pinned taskbar button then show the logo. On a Windows target other than MSVC, the build warns and makes no resource.
- **Windows, the window.** The window loads that resource as its title bar icon and its taskbar icon.
- **Linux, the window.** The application ID (Wayland) and the X11 window class become `com.bizzeh.seriousx`. On X11 the window carries the logo at 64 pixels. On Wayland `winit` drops a window's icon, so the desktop takes it from the desktop file.
- **Linux, the packages.** A desktop file `com.bizzeh.seriousx.desktop` (name SeriousX, runs `seriousx`, icon `com.bizzeh.seriousx`, category Game, X11 class `com.bizzeh.seriousx`) and the logo's SVG as `com.bizzeh.seriousx.svg`. The deb and the rpm install them in `/usr/share/applications/` and `/usr/share/icons/hicolor/scalable/apps/`. The tar archive carries both beside the program.
- A build that is run without installing a package, on GNOME on Wayland, still shows the default icon: the desktop file must be installed.

## Tests

- The pixels: the size; transparent corners; red left of the centre, green right of it; white on a stroke of the X and of the S; part-transparent pixels on the circle's edge.
- The icon resource: its layout (the empty first entry, one icon entry per size, the group entry naming each size and its ID), and each image's header and length.
- The window's attributes: the application ID on Linux.

## Done when

- The checks pass on Windows and Linux.
- The built `seriousx.exe` holds the icon, read back from the file.
- The desktop file passes `desktop-file-validate`, if it is installed.
- The owner sees the logo in the Windows title bar and taskbar, and on GNOME with the package installed.
