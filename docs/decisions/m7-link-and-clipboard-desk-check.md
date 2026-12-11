# M7: Opening the sign-in link and copying the code

Task T124 in [Phase 8](https://github.com/bizzehdee/seriousx/milestone/8), from the owner's feedback on T79 on 2026-12-10: "i had to manually type the link, and the code. i would prefer to be able to click the link, and copy the code to the clipboard".

## Candidates

Measured on 2026-12-10 by adding each to the workspace and listing the packages that `Cargo.lock` gained.

| Candidate | New packages | Notes |
|---|---|---|
| `egui-winit` features `clipboard` and `links` | 29 | `egui-winit` turns on `arboard`'s `image-data`, which brings `image`, `png`, `tiff` and `zune-jpeg`, which the client never uses. Native Wayland clipboard through `smithay-clipboard`. |
| `links`, `arboard` without default features, `smithay-clipboard` | 10 | `smithay_clipboard::Clipboard::new` is `unsafe` (a raw Wayland display pointer), which dependency rule 5 forbids in `app`. |
| `links`, `arboard` without default features | 4 | `arboard`, `clipboard-win`, `error-code`, `webbrowser`. No unsafe code in `app`. On Linux, the X11 clipboard. |
| `links`, `arboard` with `wayland-data-control` | 11 | Works only where the compositor offers the data-control protocol. |

Licences of the 29 packages: MIT, Apache-2.0, Zlib, BSD-3-Clause, BSL-1.0 (`clipboard-win`, `error-code`), Unlicense and 0BSD, alone or as alternatives. Each is compatible with `GPL-3.0-or-later` ([constraints](../constraints.md#licence)).

Advisories: an OSV batch query for all 29 packages at their locked versions found none (`research/sources/osv-t124-clipboard-links-tree-2026-12-10.json`).

Maintenance, from crates.io on 2026-12-10: `webbrowser` 1.2.8, released 2026-11-29; `arboard` 3.7.0, 2026-10-15, maintained by 1Password; `smithay-clipboard` 0.7.3, 2025-11-02.

## Decision

The owner chose `egui-winit`'s `links` feature and `arboard` 3.7.0 without default features: 4 new packages and no unsafe code in `app`. The owner first chose the 10-package candidate; it was dropped when its constructor turned out to be `unsafe`.

On Linux `arboard` uses the X11 clipboard. The development machine runs GNOME 50 on Wayland with XWayland, whose X11 clipboard GNOME is expected to share with Wayland programs. The owner's check of T124 confirmed it: the copied code pasted into the browser.

A link opens only when its address begins with `https://`: the address comes from Microsoft's answer, and nothing else is handed to the system's browser.
