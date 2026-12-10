# Phase 5: Decode and render (M4)

## Goal

Implement the `core` traits, `pipeline`, `decoder-gpu-video`, `decoder-test-pattern` and `renderer-wgpu` on Linux, as designed in [Architecture](../docs/architecture.md). This phase delivers the [Video stream](../docs/features.md#video-stream), [Backend selection and manual override](../docs/features.md#backend-selection-and-manual-override), the [Test-pattern decoder](../docs/features.md#test-pattern-decoder), the [Latency overlay](../docs/features.md#latency-overlay) and the keyframe request path of [Stream recovery](../docs/features.md#stream-recovery). Verify assumption A7 in [Risks](../docs/risks.md) when the phase starts. The owner must run the acceptance test against the real console.

## Tasks

No task is drafted yet. Draft the tasks when this phase starts.

## Done when

- Live video appears in a window.
- `--decoder=test-pattern` shows the test pattern.
- The overlay shows the delay from "frame received" to "frame presented".
- The measured delay per stage is reported to the owner.

## Open questions

None.

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-12-10 | Created | Goal and done conditions from milestone M4 of the owner's handover. |
