# T111: Settings window

## Source

- Phase document: [Phase 8](../tasks/task_phase_8.md): the settings window shows the client's options, changes them and stores them in the configuration file. Done condition: an option changed in the settings window is in effect after a restart of the client.
- The owner's choices, 2026-12-10: the options are the input device, the window mode, the decoder, the renderer, the present mode and the recordings folder (key bindings are T112's); `seriousx.toml` is edited in place with `toml_edit`, keeping comments ([desk check](../docs/decisions/m7-settings-file-desk-check.md), approved); the window is a screen of the main window, opened from the console picker; the window mode stays in T110's state file.
- Features served: [User interface](../docs/features.md#user-interface), [Configuration](../docs/features.md).

## Behaviour

- The console picker gains "Settings". The settings screen shows each option with its current value, and "Save" and "Cancel". Cancel and Save return to the picker.
- **Input device:** "First controller", "Keyboard and mouse", and each connected controller by name; a stored controller that is not connected shows as "<name> (not connected)". Stored as `[input] input_device`, as today.
- **Window mode:** windowed, fill screen, and exclusive where offered. Saved to T110's state file and applied at once on Save.
- **Decoder** and **renderer:** "Automatic", or a backend of this build by name (`gpu-video`; `wgpu`), excluding those meant for overrides only (the test pattern). Stored as `[video] decoder` and `[video] renderer`; "Automatic" removes the key.
- **Present mode:** no tearing (the default), vsync, mailbox, immediate, each with the line that `--present-mode` gives. Stored as `[video] present_mode` (`"no-tearing"`, `"vsync"`, `"mailbox"`, `"immediate"`).
- **Recordings folder:** a field, empty for the Videos folder of T117, with "Select folder" beside it, which opens the system's folder chooser and puts the chosen folder in the field (added at the owner's check, 2026-12-10, with `rfd` approved after its [desk check](../docs/decisions/m7-folder-chooser-desk-check.md)). Stored as `[recording] folder`; empty removes the key. On Save, a folder that is not a whole path, or does not exist, is refused with one line, and nothing is saved.
- **When options apply:** the input device and the recordings folder from the next session; the window mode at once; the decoder, the renderer and the present mode from the next start of the client, which the screen says beside them.
- **The file:** Save edits `seriousx.toml` at the default path: it creates the folder and the file when missing, changes only the keys above, and keeps every other key, comment and blank line. It writes a temporary file beside it and renames it over the old one, keeping the old file's permissions (a new file is the user's alone on Unix). A file that cannot be read or parsed is not overwritten: Save shows "The configuration file could not be read." and keeps the screen. A write that fails shows "The settings could not be saved."
- **Reading:** the new keys are optional. `seriousx play` reads them too: `--decoder`, `--renderer` and `--present-mode` replace them, as `--input-device` replaces `input_device`. A relative `folder`, an unknown `present_mode` or an empty or over-long `decoder` or `renderer` makes the file invalid, as an unknown key does today.

## Units of work

1. **Reading.** `config.rs`: the `[video]` and `[recording]` tables; `cli.rs`: the flags over the file for `play` and the UI (`--present-mode` loses its fixed default). Tests: the new keys load; the invalid values are refused; a flag replaces a key; no flag and no key gives today's defaults.
2. **Writing.** New `crates/app/src/config_edit.rs` with `toml_edit`: the settings to the file, as above. Tests in a temporary folder: a file with comments keeps them and its other keys; "Automatic" and an empty folder remove their keys; a missing file and folder are created; an invalid file is not overwritten; no temporary file is left; on Unix a new file is the user's alone.
3. **Backends.** `seriousx-pipeline`: the names of the decoders and renderers that the selection tries without an override. Test: the names of this build.
4. **Screen.** New `crates/app/src/settings_screen.rs`: the draft of the options, its checks and drawing; `screens.rs`: "Settings" on the picker, the settings screen and its actions; `play.rs`: Save writes the file, applies the window mode through the window thread, and the next session uses the new input device and recordings folder. Tests: a draft from the stored options and back; the folder checks; the screen's actions. Done when the workspace checks pass.
5. **Documents and owner check.** `docs/features.md`, with a revision row; the phase document's open question on the options closed, with a revision row. The owner, on Linux: changes each option and saves; `seriousx.toml` holds them and keeps its comments; after a restart the screen shows them and they are in effect (the controller followed, the recording's default folder, the window mode, and the decoder, renderer and present mode in the log). Done when the owner reports it.

## Done when

- The tests of units 1 to 4 pass, and `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo test --workspace --locked` pass.
- The owner's check of unit 5 is reported.
- T111 is ticked.
