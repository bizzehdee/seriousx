# BUG-28: The window, the taskbar and the program show the system's default icon, not the logo

## Spec

[spec-BUG-28](../specs/spec-BUG-28.md)

## Work carried out

- `crates/app/src/app_icon.rs` (new): the logo's shapes, moved from `logo.rs`, and `rgba`, which draws them into pixels from a grid of samples in each pixel (8 by 8 below 64 pixels, 4 by 4 from 64). It also holds the icon resource's ID. Standard library only, so the build script includes it.
- `crates/app/src/logo.rs`: the loading screen's logo takes its shapes from `app_icon`; its drawing is unchanged.
- `crates/app/build/icon_resource.rs` (new): writes a compiled resource file with one 32-bit bitmap and mask for each image, and their group.
- `crates/app/build.rs` (new): on a Windows MSVC target, writes the logo at 16, 20, 24, 32, 40, 48, 64 and 256 pixels into `seriousx-icon.res` and links it into `seriousx.exe`. On another Windows target it warns.
- `crates/app/src/play.rs`: on Windows the window loads the resource as its window and taskbar icon. On Linux the application ID and X11 class are `com.bizzeh.seriousx`, and the window carries the logo at 64 pixels for X11.
- `packaging/linux/com.bizzeh.seriousx.desktop` (new). The deb and rpm (`crates/app/Cargo.toml`) install it and `docs/design/logo.svg` as `com.bizzeh.seriousx.svg` in the hicolor theme; `packaging/linux/tar.sh` puts both in the archive.
- Documents: `docs/features.md`, `docs/design/logo.md`, and the learning `window-icons-by-platform.md`.

## Deviations from the spec

- No test reads the window's attributes for the application ID: `winit` keeps them private. A Linux test checks instead that the desktop file is named after the ID and names it as its icon and X11 class.
- The window's small icon is loaded at the system's default icon size, not the small size: the app has no safe call to ask Windows for the small size. Windows scales it down for the title bar.

## Verification

- Windows: `cargo fmt --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, the build and `cargo test --workspace --locked` pass: 678 passed, 0 failed.
- Linux (WSL): the same checks pass, 709 passed, 0 failed, and `desktop-file-validate` accepts the desktop file.
- The built `seriousx.exe` holds one icon; Windows drew each size from the file correctly. In a run of `seriousx play --decoder test-pattern`, the window answered `WM_GETICON` with the logo for both the small and the big icon, and so did its console window.
- The owner, 2026-12-11: "windows icons work now".
- Unverified: GNOME with the package installed, and X11; no package was built.
