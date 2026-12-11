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

## Done when

- The checks pass on Windows and WSL.
- The owner's next hitch with this build names the step. The fix is a later step of this spec.
