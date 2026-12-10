# T63: Decision record for assumption A7 on the Linux target machine

## Spec

[spec-TASK-63](../specs/spec-TASK-63.md)

## Work carried out

1. **Measurement and record.** Recorded the owner's console on the Linux machine with `seriousx record --output target/probe/t63.h264 --seconds 30 --verbose`: 1,292 frames, 71,461,365 bytes, 22.0 seconds of video. Ran the ignored recorded-stream test on the AMD GPU with that file; it failed on a change of picture size (see Deviations). Ran it again on a copy that starts at frame 13; it passed. Added a "Measured on Linux" paragraph to the A7 section of `docs/decisions/m4-decode-render-desk-check.md`, and updated the A7 row of `docs/risks.md` with its revision row. No test added: the task records a measurement.

## Deviations from the spec

- The spec named one test run on the recording. On the whole recording the test failed: the recording changes picture size twice at its start, and the test asserts one size. The measurement was taken instead on a copy of the recording that starts at frame 13, the IDR picture after the last size change, cut with a script under `target/probe/`. The copy drops 13 of the 1,292 frames. The test's assumption is recorded as bug B5; the spec put changes to the test out of scope.
- The spec did not name a check of the recording's sequence parameter sets. A script under `target/probe/` read them to find the cause of the failure, by elimination.
- The record command also had `--verbose`, and ran under `timeout 180`. The recording holds 22.0 seconds of video, not the 30 that `--seconds` asked for; the cause was not investigated.

## Verification

- Whole recording: the test panicked at `crates/decoder-gpu-video/tests/recorded_stream.rs:130` with `left: (2560, 1440)`, `right: (1280, 720)`, after decoding pictures of both sizes without a decode error.
- Copy from frame 13: `1279 of 1279 frames of (2560, 1440) decoded in 2.82 s, 2.20 ms each; 0 keyframe requests`, test passed. Each frame gave its picture before the next was submitted, which is what the test asserts.
- Two live sessions on the machine earlier the same day, of 2,075 and 20,463 frames, logged no "the decoder held a frame" warning.
- The recording and its copy are under `target/`, which git ignores. `git status` shows neither.

## Follow-up

- B5: the recorded-stream test fails on a recording whose picture size changes.
