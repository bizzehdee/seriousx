# T117: Recording in the stream view

## Spec

[spec-TASK-117](../specs/spec-TASK-117.md)

## Work carried out

1. **Recorder.** New `crates/app/src/recording.rs`: the NAL units of an Annex B frame, whether a frame holds an IDR slice, the last SPS and PPS of the stream, the file made only if it does not exist (mode 0600 on Unix) with a line for each failure, `Recording`, which writes from the first keyframe with the parameter sets first when the keyframe lacks them, and `Recorder`, which the stream bar starts and stops and which gives the badge's text. The default name and the path of a typed name are there too.
2. **Default name.** `crates/app/src/user_dirs.rs`: `user_videos_dir`, from `XDG_VIDEOS_DIR` in `user-dirs.dirs`, else `Videos` in home (`%USERPROFILE%\Videos` on Windows), else home. `crates/app/src/utc_time.rs`: `stamp_utc` for `YYYYMMDD-HHMMSS`, sharing the date code that `format_utc` uses.
3. **Bar and badge.** `stream_bar.rs`: "Record" and "Stop recording", the name field with "Start" and "Cancel" (Enter and Escape) and its failure line; `show` gives a `BarAction`, and the bar stays while the field is open. New `crates/app/src/recording_badge.rs`: the red "● REC mm:ss" badge and the note of a failed write. `play.rs`: `SessionBar` keeps the `Recorder`, acts on the bar's actions and draws the badge; the screen gives each frame to the recorder before the decoder and asks for a keyframe while a recording waits for one; the session's end stops the recording. The window thread holds back a key press while a text field has focus, and lets releases through.
4. **Documents.** `docs/features.md`, with a revision row; the learning `.learnings/egui-keyboard-focus-is-any-widget.md`.

## Deviations from the spec

- The badge is at the top right, not the top left: the delay overlay is at the top left.
- One more failure line: "Name the file with its whole path." when a name is not a whole path and no home folder is known.
- A key press is held back when egui's focused widget is a text field (`text_edit_focused`), not whenever egui reports the key as consumed: a button focused by Tab would otherwise take every key from the console. Recorded as a learning.
- A refused file is logged at info with the error's kind, which the spec did not list.
- Whether the console repeats its SPS and PPS before each keyframe is not known: no recording was on disk to check when the work began. The recorder covers both cases, and its tests cover both.
- `seriousx play` has no stream bar, so it has no recording, as before.

## Verification

- `cargo fmt --all --check` and `cargo clippy --workspace --all-targets --locked -- -D warnings` pass.
- `cargo test --workspace --locked`: 501 passed, 0 failed, 4 ignored (479 before; 22 new).
- The owner, on Linux, reported that it all works: the badge, recording and stopping, the file playing, the refusal of an existing name, and no keys reaching the game while typing. The log of the run shows one recording of 4872 frames (290,195,656 bytes), the session stopped, and no warning or error. The log showed no refused start; the owner reports the refusal as checked, which may have been in a run the agent did not see.

## Follow-up

None.
