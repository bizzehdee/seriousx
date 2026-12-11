# B21: The stream hitches on the Windows laptop

## Source

- Bug: [B21](../tasks/bugs.md#b21-the-stream-hitches-on-the-windows-laptop-when-a-system-sound-plays-or-a-program-uses-the-processor-briefly).
- The owner's go-ahead on 2026-12-11 to time each part of presenting.

## Diagnosis so far

The stall is in the present stage (see the bug). Candidates: (A) `get_current_texture`; (B) the UI's run; (C) the submit or `queue.present`; (D) the decoder's own work after it stamps `decoded_at`, which the present figure also counts.

## Step 1: timing, not a fix

Instrumentation to tell the candidates apart. No behaviour changes.

1. `crates/core`: `SLOW_PRESENT_STEP`, 17 ms, one frame at 60 frames per second.
2. `crates/renderer-wgpu/src/renderer.rs`: times `get_current_texture` (A), the frame's drawing and submit (C1) and `queue.present` (C2).
3. `crates/app/src/play.rs` `Screen::show`: times the gap from the decoder's `decoded_at` to its picture's hand-over (D), the UI's run (B), `pre_present_notify` and the renderer's `present` as a whole.
4. Each part that takes longer than `SLOW_PRESENT_STEP` is logged as a warning, `a step of presenting was slow`, with the step's name and its milliseconds. Warnings are written without `--verbose` too; a step is slow only during a hitch, so the log stays quiet otherwise.

## Step 2: is it the machine or the client? Timing, not a fix

The third log (see the bug) spread the time over three steps and lost frames before any step was slow. The owner chose on 2026-12-11 to test candidate 7, the whole machine stalling, against 8, the stream's thread stalling outside the timed steps, and to run LatencyMon on the laptop during a hitch.

1. `crates/app/src/stall_watch.rs`: a thread, "stall watch", that only sleeps 1 ms at a time and warns `the client was not run for a while`, with the milliseconds, when a wake comes more than `SLOW_PRESENT_STEP` after the last. It runs while the window's screen exists and stops with it. If it is late at the same moments as the slow steps, the machine or the whole process stalled; if not, the stream's thread did.
2. `crates/app/src/play.rs`: the decoder's `submit` ("decode the frame") and the sound's hand-over ("hand over the sound") are timed.
3. `crates/transport/src/webrtc.rs`: the handling of each received packet ("handle a received packet") is timed.
4. Steps 2 and 3 warn `a step of the stream was slow`, with the step and its milliseconds, above `SLOW_PRESENT_STEP`. Written without `--verbose`, like step 1.

## Done when

- The checks pass on Windows and WSL.
- Step 1: the owner's next hitch with this build names the step. Done on 2026-12-11; it named three.
- Step 2: the owner's next hitch with this build says whether the stall watch is late with the slow steps. The fix is a later step of this spec.
