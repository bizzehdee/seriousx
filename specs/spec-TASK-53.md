# T53: `renderer-wgpu` presents a frame in system memory

## Source

- Phase document: [Phase 5](../tasks/task_phase_5.md).
- [Architecture](../docs/architecture.md#core-interfaces), rule 2: "Every renderer accepts `FrameData::Cpu`."
- The owner's decisions of 2026-12-10: `core` names `wgpu` types; the present mode is an option with the default "no tearing, newest frame".

## Scope

In scope:

- `GraphicsContext` gains the window's surface, which is absent in a context without a window. This settles the open point of T50.
- `PresentMode` in `core`: the default (mailbox where the driver has it, else vsync), `Vsync`, `Mailbox` and `Immediate`.
- `renderer-wgpu`:
  - a painter that uploads the two planes of an `Nv12Planes` picture and draws it into any target as RGB, scaled to fit with the picture's shape kept and black bars beside it;
  - the renderer, which owns the surface configuration, presents a frame and follows a resize;
  - the backend with the name `wgpu`. Its probe fails with a reason when the context has no surface.

Out of scope:

- A frame in GPU memory (T58): the renderer refuses it with `RenderError::GpuFrameNotAccepted`.
- The window (T52). The overlay (T62).

## Design

- Colour: the recorded stream names no colour space. The renderer converts with the BT.709 matrix in limited range, which is the convention for high-definition video without a colour description. The test pattern uses the same.
- The converted values are already gamma-encoded, so the renderer draws into a view of the surface without the sRGB suffix. Otherwise the GPU would encode them a second time.
- A present mode that the driver lacks falls back to vsync, which every driver has, and the renderer logs a warning.
- A surface that is outdated or lost is configured again and the frame is dropped. That is not an error: the next frame shows.
- Unsafe code: none is needed.

## Done when

- Tests without a GPU, on the `noop` backend: the shader and the pipeline pass `wgpu`'s validation, and so do an upload and a draw; the fit of a picture into a target for a wider, a taller and an equal target; the choice of the present mode from what a driver offers; the probe's refusal without a surface.
- A test on a real GPU, ignored by default: known NV12 colours come out as the expected RGB values, and the bars beside a narrower picture are black.
- The checks pass on Windows and on Linux. The GPU test passes on the Windows development machine.

## Checks

The four commands of the workspace, on Windows and in WSL, and `cargo test -p seriousx-renderer-wgpu --locked -- --ignored` on Windows.
