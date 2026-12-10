# B5: The recorded-stream test fails on a recording whose picture size changes

## Source

- Bug entry: [B5 in tasks/bugs.md](../tasks/bugs.md).
- Root cause: `each_frame_of_a_recording_gives_its_picture_at_once` in `crates/decoder-gpu-video/tests/recorded_stream.rs` asserts that every picture has the size of the first. A stream may set a new size with a new sequence parameter set, and the console did so in the first 13 frames of a recording made in T63.
- Evidence: the recording's sequence parameter sets declared 2560 by 1440 for frames 0 and 1, 1280 by 720 for frames 2 to 12, and 2560 by 1440 from frame 13, read with a script. The test panicked with `left: (2560, 1440)`, `right: (1280, 720)`. The decoder gave 1280 by 720 and then 2560 by 1440, in the order of the parameter sets, without an error.

## Scope

In scope:

- The size check of the recorded-stream test: a frame that carries a sequence parameter set may change the picture size; any other frame must keep it.
- Unit tests of that check, which run without a GPU or a recording.

Out of scope:

- Any change to the decoder, the renderer or the recording tool.
- Committing a recording.
- Whether the renderer handles a size change, which the live sessions of 2026-12-10 showed but no test covers.

## Units of work

1. **Regression test.** In `crates/decoder-gpu-video/tests/recorded_stream.rs`, add `PictureSize`, which holds the current picture size and has `check(&mut self, new_sequence: bool, size: (u32, u32)) -> Result<(), String>`, first with the present behaviour: the first size is kept and any other size is an error. Add a function `carries_a_sequence_parameter_set(frame: &[u8]) -> bool`. Add two tests: `a_new_sequence_may_change_the_picture_size` (sizes 2560 by 1440, 1280 by 720 and 2560 by 1440, each change on a frame that carries a sequence parameter set, must pass) and `a_frame_of_the_same_sequence_keeps_the_picture_size` (a change on a frame without one must be an error), and a test of `carries_a_sequence_parameter_set`. Done when the first test fails with the present behaviour and the others pass.
2. **Fix.** Make `PictureSize::check` accept a new size when `new_sequence` is true, and make `each_frame_of_a_recording_gives_its_picture_at_once` use it, with `carries_a_sequence_parameter_set` of each submitted frame, in place of its `assert_eq!` on the first size. Its closing line prints the last size. Done when every test in the file that runs without `--ignored` passes, and the workspace checks pass.

## Done when

- `a_new_sequence_may_change_the_picture_size` failed before the fix and passes after it.
- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo test --workspace --locked` pass.
- The bug entry is `fixed`, with its spec and summary linked.
