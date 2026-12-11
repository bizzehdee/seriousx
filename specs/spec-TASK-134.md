# T134: A setting for starting a session by itself

## Source

- Phase document: [Phase 10](../tasks/task_phase_10.md). The owner asked on 2026-12-11 for a choice: start a session by itself when the account has one console, start on the last console connected, or never start without the user. The default keeps today's behaviour, the only console (T80).

## Behaviour

- **Setting.** `start` in a new `[session]` table of `seriousx.toml`: `only-console` (the default), `last-console` or `never`. The settings window has a row "Start a session" with the three choices; "Save" writes the key, as for the other options. It applies the next time the picker lists the consoles.
- **When the picker lists the consoles before the first session** (after a session the picker never starts one by itself, as now):
  - `only-console`: a list of one console starts a session on it; more than one is shown to choose from.
  - `last-console`: when the last console is in the list, a session starts on it; otherwise the list is shown, also when it has one console.
  - `never`: the list is shown.
- **The last console.** When a session in the window shows its first picture, the console's server ID is written to `session.toml` in the client's state folder, next to `window.toml`, with the same folder rights and the same write through a temporary file. A missing or unreadable file means no last console, with a note in the log. The server ID is never logged.
- `seriousx play` and the other subcommands are unchanged.

## Units of work

1. **Setting and picker.** `config.rs` (`SessionSection`, `SessionStart`), `config_edit.rs` (the key), `settings_screen.rs` (the row), `screens::after_list` (the choice). Tests: the file's three values and a wrong one; the writer sets and removes the key; each start rule with one console, several, the last console present and absent, and after a session.
2. **The last console.** A module `last_console.rs` with `load` and `save`, and the call in `play.rs` after the first picture. Tests: a saved ID is loaded, a missing or invalid file gives none, no temporary file is left, the folder's rights on Unix.
3. **Documents.** The User interface and Settings window sections of `docs/features.md`, and `docs/data.md` for the new state file.

## Done when

- The checks pass on Windows and Linux.
- Unverified until the owner runs it: each of the three choices in the window against the console.
