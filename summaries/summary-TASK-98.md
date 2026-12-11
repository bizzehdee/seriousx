# T98: Keyframe recovery under packet loss

Task: [Phase 10](../tasks/task_phase_10.md). Closed on 2026-12-11 in the owner's audit of open tasks. No spec was written: the work was done by earlier tasks, listed below.

## What delivers it

- A frame that the transport could not assemble whole arrives with `contiguous` false; the `gpu-video` decoder then signals the data loss to `gpu-video` (`crates/decoder-gpu-video/src/decoder.rs`), whose decoder waits for the next IDR picture (T57).
- A decoder that waits for a keyframe, or that fails, gives `Decoded::KeyframeWanted` through `RecoveringDecoder` (`crates/pipeline/src/recovery.rs`, T61), which asks for a keyframe (`Wants::Keyframe` in `crates/app/src/play.rs`).
- The client sends the keyframe request on the control channel at once, and at most once in 500 ms (`crates/app/src/live_session.rs`, T60).

## Verification

- The tests of T60 and T61: `a_keyframe_that_a_sink_asks_for_is_requested_at_once_and_once_in_a_short_time` in `crates/app/tests/record.rs`, and the recovery tests in `crates/pipeline/src/recovery.rs`.
- Live, on Windows and on Linux: each session logs "frames are dropped until a keyframe arrives", asks for a keyframe, and the picture then shows (the owner's runs of 2026-12-10 and 2026-12-11).

## Deviations

- No spec or work of its own: the task was found done in the audit.

## Not verified

- Recovery under real packet loss, such as over Wi-Fi: that is T100's test.
