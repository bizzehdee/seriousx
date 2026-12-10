# T111: The settings window

## Spec

[spec-TASK-111](../specs/spec-TASK-111.md)

## Work carried out

1. **Configuration.** `crates/app/src/config.rs`: the `[video]` table (`decoder`, `renderer`, `present_mode`) and the `[recording]` table (`folder`), with checked types: a backend name of 1 to 64 bytes, the four present modes, and a recordings folder that is a whole path. `cli.rs`: `--present-mode` has no default, and `video_options` gives each session option from the command line, else the file, else the default. Four tests in `config.rs` and three in `cli.rs`.
2. **Writing the file.** New `crates/app/src/config_edit.rs`: `save` edits `seriousx.toml` in place with `toml_edit` 0.25.21, so that the user's other keys and comments stay; it refuses a file that cannot be read, checks that the result is a valid configuration, and writes a temporary file (0600) that it renames over the old one, keeping its permissions. Six tests.
3. **Backends.** `crates/pipeline/src/candidates.rs`: `decoder_names` and `renderer_names`, the backends of this build that the selection uses; one test.
4. **Screen.** New `crates/app/src/settings_screen.rs`: the draft of the options, its checks and drawing, "Select folder", Save and Cancel. `screens.rs`: "Settings" on the console picker, the settings screen, its actions and the folder chosen. `play.rs`: Save writes the file and the next session uses the new input device and recordings folder; the window mode goes through `ToWindow::SetMode` to `ModeSwitch::set` on the window thread, and the window thread publishes the mode in `WindowState`; the session bar takes the recordings folder of the settings; the folder chooser is awaited in the screens loop. Ten tests across the two files.
5. **Documents.** `docs/features.md` with a revision row (and the stale status of backend selection corrected); the phase document's open question on the settings' options closed with a revision row; the desk checks `docs/decisions/m7-settings-file-desk-check.md` and `docs/decisions/m7-folder-chooser-desk-check.md`, with their OSV queries in `research/sources/` and index rows; the learning `.learnings/rfd-folder-chooser-on-linux.md`.

## Deviations from the spec

- "Select folder" beside the recordings folder, which opens the system's folder chooser, was added at the owner's request during the owner's check. It needed a new dependency, `rfd` 0.18.0 (MIT; three new packages, one of them macOS-only; no advisory), approved by the owner after its [desk check](../docs/decisions/m7-folder-chooser-desk-check.md). The spec was updated to name it.
- `present_mode` is always written on Save, even when it is the default (`no-tearing`): the screen offers the four modes and no "default" entry. The other options remove their keys when left at the default.
- The input mapping from a stored name to a device moved from `cli.rs` into `settings_screen::InputPick`, which both use, so that the screen and `seriousx play` read the file the same way.
- The tests' recordings folder is a per-platform constant (`C:/data/clips` on Windows), so that the whole-path check holds on both systems.

## Verification

- `cargo fmt --all --check` and `cargo clippy --workspace --all-targets --locked -- -D warnings` pass.
- `cargo test --workspace --locked`: 553 passed, 0 failed, 4 ignored (529 before; 24 new).
- The owner, on GNOME (Wayland): "all works". The log of the folder chooser's run: the chooser opened and closed with a folder chosen, the settings were saved, no warning or error. The file was created with mode 0600, holding only the options changed from their defaults and `present_mode`.
- Exclusive full screen from the settings is not offered on Wayland and is unverified on X11 and Windows, as for T110.

## Follow-up

None.
