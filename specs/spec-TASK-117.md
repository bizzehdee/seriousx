# T117: Recording in the stream view

## Source

- Phase document: [Phase 8](../tasks/task_phase_8.md): a control in the stream view that starts and stops writing the console's video to an H.264 file that the user names, as `seriousx record` does. An existing file is never overwritten.
- Features served: [User interface](../docs/features.md#user-interface), and the recording of [`seriousx record`](../docs/features.md).
- The owner's choices, 2026-12-10: the name is typed in a field in the stream bar, filled with a default; the default folder is the Videos folder, or the home folder when it does not exist; while recording, a badge shows on the video at all times, also when the bar is hidden.

## Behaviour

- The stream bar gains "Record" beside "End session". "Record" opens a field beneath them, filled with `<Videos>/seriousx-<YYYYMMDD>-<HHMMSS>.h264` in UTC, with "Start" and "Cancel". A name that is not an absolute path is taken inside the Videos folder. The name is used as typed: no extension is added.
- The bar stays shown while the field is open. While it is open, key presses that the field takes are not sent to the console; today every key goes to the console while the window has focus.
- "Start" creates the file only if it does not exist (create-new; on Unix, readable and writable by the user only, as the message captures are). A failure keeps the field open with one line: "A file with that name exists.", "That folder does not exist.", "That folder cannot be written to.", "Name a file." or "The file could not be created.".
- Once the file exists, the badge "● REC 00:00" shows at the top left of the video, red, counting from the first frame written, and "Record" reads "Stop recording". A keyframe is asked of the console, and frames are written from the first keyframe (a frame with an IDR slice) on, in Annex B form as they arrive, as `seriousx record` writes them. If that keyframe lacks the SPS and PPS, the last ones seen in the stream are written before it, so the file starts decodable.
- "Stop recording", the end of the session, or the window closing ends the file and the badge. If a write fails, the recording stops, and the badge shows "The recording stopped: the file could not be written." for 5 seconds.
- The log says that a recording started, and when it ends, its frames and bytes; a failed write is a warning with the error's kind. The log never holds the file's path, which can hold the user's name.
- Frames are written on the draw thread through a buffered writer. Writes go to the page cache; a disk that stalls would delay the picture, which the delay overlay would show. No writer thread unless the owner's check shows a delay.

## Units of work

1. **Recorder.** New `crates/app/src/recording.rs`: the NAL units of an Annex B frame (3- and 4-byte start codes), whether a frame holds an IDR slice, the last SPS and PPS seen, creating the file (create-new, the user-only mode on Unix) with the failure lines above, and `Recording`, which writes from the first keyframe on and counts frames and bytes. Tests: NAL splitting; keyframe detection; nothing is written before a keyframe; parameter sets are written first when the keyframe lacks them and not twice when it has them; an existing file is refused and left as it was; each failure line. Done when they pass.
2. **Default name.** `crates/app/src/user_dirs.rs`: the Videos folder from `XDG_VIDEOS_DIR` in `$XDG_CONFIG_HOME/user-dirs.dirs` (forms `"$HOME/…"` and `"/…"`), else `$HOME/Videos`, on Windows `%USERPROFILE%\Videos`, and the home folder when the folder does not exist; the UTC date and time of a `SystemTime` for the name, computed without a new dependency. Tests with the environment and the file's text injected, and a fixed time. Done when they pass.
3. **Bar and badge.** `stream_bar.rs`: "Record" / "Stop recording", the field with "Start" and "Cancel" and its failure line; `show` gives an action (end the session, start a recording with a path, stop it). A new `crates/app/src/recording_badge.rs` draws the badge and the stop note. `play.rs`: the screen keeps the recording, feeds it each frame and the parameter sets, asks for a keyframe when one starts, and ends it with the session; the window thread does not hand the console a key press that egui took. Done when the workspace checks pass.
4. **Documents and owner check.** `docs/features.md`, with a revision row; a learning if the work finds one. The owner, on Linux, in `seriousx`: record for some seconds and stop; the badge shows and counts; the file plays (for example with `mpv` or `ffplay`); "Start" with that file's name again shows "A file with that name exists." and the file is unchanged; typing the name sends no keys to the game. Done when the owner reports it.

## Done when

- The tests of units 1 and 2 pass, and `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo test --workspace --locked` pass.
- The owner's check of unit 4 is reported.
- T117 is ticked.
