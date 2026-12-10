# B5: The recorded-stream test fails on a recording whose picture size changes

## Spec

[spec-BUG-5](../specs/spec-BUG-5.md)

## Work carried out

1. **Regression test.** Added `carries_a_sequence_parameter_set` and `PictureSize` to `crates/decoder-gpu-video/tests/recorded_stream.rs`, with `PictureSize::check` keeping the first size as before. Added `a_new_sequence_may_change_the_picture_size`, `a_frame_of_the_same_sequence_keeps_the_picture_size` and `a_frame_with_an_sps_is_told_apart`. `a_new_sequence_may_change_the_picture_size` failed with `left: Err("the size changed from (2560, 1440) to (1280, 720)")`; the other two passed.
2. **Fix.** `PictureSize::check` now takes a new size when the frame carries a sequence parameter set, and returns an error when a frame without one changes the size. `each_frame_of_a_recording_gives_its_picture_at_once` uses it in place of its `assert_eq!` on the first size, and its closing line prints the last size.

## Deviations from the spec

None.

## Verification

- `cargo test -p seriousx-decoder-gpu-video --test recorded_stream --locked`: 4 passed, 1 ignored, after the fix.
- `cargo fmt --all --check`, and `cargo clippy --workspace --all-targets --locked -- -D warnings`: no output, exit 0.
- `cargo test --workspace --locked`: 387 passed, 0 failed, 4 ignored.
- Unverified: the ignored test on a recording whose size changes. The T63 recording was deleted at the owner's request before this fix, so the test has not run on one since.

## Follow-up

None.
