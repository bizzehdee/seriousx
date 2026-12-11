# T133: An option for the highest stream resolution

## Source

- Phase document: [Phase 10](../tasks/task_phase_10.md). [Record of T132](../docs/decisions/m9-stream-resolution.md): the system name in `x-ms-device-info` chooses between the console's own output size (`windows`) and 720p (`android`, as both references label it). The owner chose on 2026-12-11 to build the option with these two levels.

## Behaviour

- **Signalling.** `SignallingClient::with_resolution(StreamResolution)`: `ConsoleOutput`, the default, sends today's header with `windows`; `Hd720` sends the same header with `android`. Nothing else in a request changes, as in the references.
- **Setting.** `max_resolution` in the `[video]` table of `seriousx.toml`: `console` (the default) or `720p`. The settings window has a row "Highest resolution": "The console's own" or "720p". As the decoder and the renderer, it applies from the next start of the client.
- **Command line.** `--max-resolution <console|720p>` on `play` and `record` replaces the file's value; the other subcommands that start a session (`session`, `consoles`) take the file's.
- The log says which level a session asks for, at debug level, as part of the session's start.

## Units of work

1. **Option.** `crates/signalling` (the type and the header), `config.rs`, `config_edit.rs`, `settings_screen.rs`, `cli.rs`. Tests: each level sends its header's system name, checked with the test server; the file's two values and a wrong one; the writer's key; the command line's option on `play` and `record`, its default, a wrong value; the command line replaces the file.
2. **Documents.** `docs/features.md` (a new section's status, the Settings window and the Command-line tool), `docs/data.md`.

## Done when

- The checks pass on Windows and Linux.
- Unverified until the owner runs it: a session with `--max-resolution 720p`, and the picture size it gives (the `--verbose` log of `seriousx record` names the size), and whether anything else changes.
