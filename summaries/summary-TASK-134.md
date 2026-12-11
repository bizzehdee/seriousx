# T134: A setting for starting a session by itself

## Spec

[spec-TASK-134](../specs/spec-TASK-134.md)

## Work carried out

1. **Setting.** `config.rs`: `SessionSection` with `start`, and `SessionStart` (`only-console`, `last-console`, `never`; the first is the default). `config_edit.rs`: `Settings::session_start` and the key `[session] start`. `settings_screen.rs`: the row "Start a session" with "By itself when the account has one console", "By itself on the last console connected" and "Only when I choose a console"; the default is saved as no key.
2. **Picker.** `screens::after_list` takes the rule and the last console's server ID: before the first session it starts on the only console, on the listed last console, or not at all, as the rule says; after a session it never starts one. `play.rs` passes the rule, which a saved setting changes for the next listing, and the last console, read at each listing.
3. **The last console.** `last_console.rs`: `load`, `save` (a TOML string through a temporary file, in the state folder that `window_mode::folder_builder`, now shared, creates for the user alone on Unix) and `remember`. A session in the window that showed a picture remembers its console when it ends, also when the window was closed.
4. **Tests.** The file's three values and two refused ones; the writer saves and removes the key; the settings draft's default; the start rules: the last console started when listed, the list shown without it or with one that is gone, `never` with one console, and no start after a session under any rule; the state file saved, loaded, refused, with no temporary file left and the folder's rights on Unix.
5. **Documents.** `docs/features.md` (User interface, Settings window) and `docs/data.md`.

## Deviations from the spec

- The spec said the last console is written when the session shows its first picture. It is written when that session ends, if it showed a picture, also when the window is closed: the screens loop has no step at the first picture. A client that stops without ending its session does not remember the console.
- The writer leaves an empty `[session]` table when the default removes the key, as it does for the other tables; the test checks the key, not the table.

## Verification

- On Windows: 595 tests passed, none failed; `cargo fmt`, `cargo clippy` with warnings as errors, and the build pass.
- In WSL: 623 tests passed, none failed; the same commands pass.

## Not verified

- Each of the three choices in the window against the console: the owner's check.

## Follow-up

None.
