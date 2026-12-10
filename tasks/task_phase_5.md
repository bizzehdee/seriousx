# Phase 5: Decode and render (M4)

## Goal

Implement the `core` traits, `pipeline`, `decoder-gpu-video`, `decoder-test-pattern` and `renderer-wgpu` on Linux, as designed in [Architecture](../docs/architecture.md). This phase delivers the [Video stream](../docs/features.md#video-stream), [Backend selection and manual override](../docs/features.md#backend-selection-and-manual-override), the [Test-pattern decoder](../docs/features.md#test-pattern-decoder), the [Latency overlay](../docs/features.md#latency-overlay) and the keyframe request path of [Stream recovery](../docs/features.md#stream-recovery). Verify assumption A7 in [Risks](../docs/risks.md) when the phase starts. The owner must run the acceptance test against the real console.

## Tasks

- [x] T47: Decision record for the current `gpu-video`, `wgpu` and `winit` releases: versions, licences, maintenance state, how `gpu-video` creates the device and selects the adapter, and how its frame sorter is configured. This is the desk check for assumption A7.
- [x] T48: Frame types in `core`: `FrameData`, `Nv12Planes`, `GpuTexture`, and `VideoFrame` with both timestamps.
- [x] T49: Error types in `core`: `DecodeError` that reports whether a new keyframe is required, `RenderError`, and `Unsupported` with a reason.
- [x] T50: Backend traits in `core`: `VideoDecoder`, `Renderer`, `DecoderBackend`, `RendererBackend`, and `GraphicsContext`.
- [x] T51: `decoder-test-pattern`: moving NV12 frames in system memory.
- [x] T52: Window in `app`: one `winit` window that gives the renderer a surface and reports each resize.
- [x] T53: `renderer-wgpu`: present a `FrameData::Cpu` frame.
- [x] T54: `GraphicsContext` creation in `pipeline`: through `gpu-video` first, then a plain `wgpu` device on any available backend.
- [x] T55: Backend selection in `pipeline`: the candidate list with one Cargo feature per backend, the probe order, and a log of the selected pair and every `Unsupported` reason.
- [x] T56: `--decoder=<name>` and `--renderer=<name>` options that override the selection.
- [x] T57: `decoder-gpu-video`: decode H.264 frames to `FrameData::Gpu`.
- [x] T58: `renderer-wgpu`: present a `FrameData::Gpu` frame, and return true from `accepts_gpu_frames` only when the decoder and the renderer share one GPU device.
- [x] T59: Live video path: each frame goes from `transport` to the decoder to the renderer with no queue between them.
- [x] T60: Keyframe request: `transport` asks the console for a new keyframe on the control channel.
- [x] T61: Recovery in `pipeline`: after a decoder error, build the next candidate or rebuild the same decoder one time, request a keyframe, and end the session with a reason when recovery fails.
- [x] T62: Latency overlay: the delay per stage from "frame received" to "frame presented", drawn with `egui`.
- [x] T63: Decision record for assumption A7 on the Linux target machine: whether `gpu-video` returns each frame immediately. Needs the owner. [Spec](../specs/spec-TASK-63.md) [Summary](../summaries/summary-TASK-63.md)
- [x] T64: Acceptance run on Linux, and the report of the measured delay per stage. Needs the owner. [Spec](../specs/spec-TASK-64.md) [Summary](../summaries/summary-TASK-64.md)
- [x] T116: Console choice in the terminal: when the account lists more than one console and `--console` is absent, `play`, `record` and `session` print a numbered list of the consoles with their power state and ask which one to use. Without a terminal to ask in, they end with the present message that names `--console`.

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
| 2026-12-10 | Changed | T116 done: the choice of a console in the terminal. |
| 2026-12-10 | Changed | T62 done: the owner saw the delay overlay. |
| 2026-12-10 | Changed | T60 and T61 done: the keyframe request on demand and decoder recovery. |
| 2026-12-10 | Changed | T59 done: the owner saw the console's screen in the play window. |
| 2026-12-10 | Added | T116: the choice of a console in the terminal, as the owner asked. |
| 2026-12-10 | Changed | T58 done: pictures in GPU memory are shown. |
| 2026-12-10 | Changed | T57 done: the `gpu-video` decoder. |
| 2026-12-10 | Changed | T52 to T56 done: the window and `play`, the renderer for frames in system memory, the GPU set-up, backend selection and its options. |
| 2026-12-10 | Changed | T49 to T51 done: the error types, the backend traits and the test-pattern decoder. |
| 2026-12-10 | Changed | T48 done: the frame types in `core`. |
| 2026-12-10 | Changed | T47 done: the desk check of the decode and render crates. |
| 2026-12-10 | Added | Tasks T47 to T64 drafted. |
| 2026-12-10 | Created | Goal and done conditions from milestone M4 of the owner's handover. |
