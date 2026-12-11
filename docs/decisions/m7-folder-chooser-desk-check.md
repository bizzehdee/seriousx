# M7: The folder chooser for the recordings folder

Task T111 in [Phase 8](https://github.com/bizzehdee/seriousx/milestone/8). Checked on 2026-12-10, before the dependency was added.

## The question

During the owner's check of T111, the owner asked for a "Select folder" button beside the recordings folder that opens the system's own folder chooser. egui has no such dialog. On Linux the chooser is reached through the desktop portal over D-Bus. On Windows it is a COM interface, which would need `unsafe` code in the app crate, and the project allows `unsafe` only in backend crates.

## The crate

`rfd` (Rusty File Dialog). The owner approved it on 2026-12-10, after this check.

| Fact | Value | Evidence |
|---|---|---|
| Version | `0.18.0`, pinned `=0.18.0` | `Cargo.lock` |
| Licence | MIT | `cargo info rfd` |
| Repository | `PolyMeilex/rfd`, not archived, last pushed 2026-11-28 | GitHub API |
| Features | `xdg-portal` and `wayland`, which are its defaults, named explicitly | its `Cargo.toml` |
| Linux | Asks the `org.freedesktop.portal.FileChooser` portal through `libdbus-1.so`, loaded at run time, so the build needs no D-Bus library. With no portal, it runs `zenity`. The `wayland` feature exports the window's surface so that the chooser opens over it | its `src/backend/xdg_desktop_portal` |
| Windows | The system's file dialog, on a thread of its own | its `src/backend/win_cid` |
| `unsafe` | In the crate's platform backends, as for the other system bindings in the tree; none in SeriousX | `grep` of the source |
| Packages it adds to the lock file | Three: `rfd`, `pollster` 1.0.3, and `objc2-uniform-type-identifiers` 0.3.2, which builds only for macOS. Its other dependencies are in the lock file already | `diff` of `Cargo.lock` |

## Advisories

The [OSV query](../../research/sources/osv-t111-rfd-tree-2026-12-10.json) for the three new packages found no advisory.

## How the client uses it

The chooser opens without blocking the window: the screens loop waits for its answer beside the window's input. The chosen folder fills the field and is checked like a typed one on Save. A folder whose name is not text is refused, because the configuration file stores text. The log says that the chooser opened and closed and whether a folder was chosen, never the path.
