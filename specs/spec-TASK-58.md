# T58: `renderer-wgpu` presents a frame in GPU memory

## Source

- Phase document: [Phase 5](../tasks/task_phase_5.md).
- [Architecture](../docs/architecture.md#core-interfaces), rule 3: "`FrameData::Gpu` is an optimisation. The renderer uses it only when `accepts_gpu_frames` is true."

## Scope

In scope:

- `GpuTexture` gains `device`: the device that holds its views. `wgpu` compares devices by identity.
- `decoder-gpu-video` fills it with the shared device.
- `Nv12Painter` draws a picture from the two plane views of a `GpuTexture`, with the same shader and fit as a picture from system memory.
- `WgpuRenderer`: `accepts_gpu_frames` is true, because it draws on the shared device. `present` takes a `FrameData::Gpu` frame whose `device` is its own, and refuses one from another device with `RenderError::GpuFrameNotAccepted`.

Out of scope:

- A decoder that gives frames in system memory when the renderer refuses GPU frames. Version 1 has one renderer, which takes both.
- Showing a decoded console stream in the window (T59).

## Done when

- Tests without a GPU: drawing from plane views passes `wgpu`'s validation; a frame whose views belong to another device is refused.
- The GPU colour test of T53 also runs through plane views and gives the same colours.
- The checks pass on Windows and on Linux.
