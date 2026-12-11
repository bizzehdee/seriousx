# T133: An option for the highest stream resolution

## Spec

[spec-TASK-133](../specs/spec-TASK-133.md)

## Work carried out

1. **Signalling.** `StreamResolution` (`Full`, the default, and `Reduced`) in `crates/signalling/src/device_info.rs`: one template of the `x-ms-device-info` value, with `os.name` `windows` for `Full` and `android` for `Reduced`. `SignallingClient::with_resolution` chooses it; every request sends it.
2. **Setting.** `ResolutionSetting` (`full`, `reduced`) as `[video] max_resolution` in `config.rs`; the key in `config_edit.rs`; the row "Highest resolution" with "Full: the console's own size" and "Reduced: 720p" in the settings window, whose default is saved as no key. The client is built with the level when it starts, and logs it at debug level.
3. **Command line.** `--max-resolution <LEVEL>` (`full` or `reduced`) on `play` and `record`, which replaces the file's value; `consoles` and `session` take the file's.
4. **Tests.** Each level's header, in the unit test and, for `Reduced`, against the test server; the file's two values and a refused `720p`; the writer's key, set and removed; the settings draft; the option on `play` and `record`, a refused value, and its absence from `session`.
5. **Documents.** `docs/features.md` (Highest stream resolution, Settings window) and `docs/data.md`.

## Deviations from the spec

- The owner renamed the levels while the task was under way: "Full" and "Reduced", `full` and `reduced` in the file and on the command line, in place of `console` and `720p`.
- No test checks that the command line's value replaces the file's when the client is built: that path needs the credential store; it is read from the code (`start_signed_in` and the `play` dispatch set the config's value before `start_signed_in_with` builds the client).

## Verification

- On Windows: 602 tests passed, none failed; `cargo fmt`, `cargo clippy` with warnings as errors, and the build pass. `seriousx play --help` lists `--max-resolution <LEVEL>` with its two values.
- In WSL: 630 tests passed, none failed; the same commands pass.

## Not verified

- A session with `--max-resolution reduced`: the picture size it gives (the `--verbose` log of `seriousx record` names it), and whether reporting Android changes anything else. The owner's check.

## Follow-up

None.
