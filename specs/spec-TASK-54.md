# T54: `GraphicsContext` creation in `pipeline`

## Source

- Phase document: [Phase 5](../tasks/task_phase_5.md).
- [Architecture](../docs/architecture.md#backend-selection-and-fallback): startup order steps 1 and 2.
- [Desk check](../docs/decisions/m4-decode-render-desk-check.md#how-the-device-is-created-and-the-adapter-selected): the application lists the adapters and requests the device through `gpu-video`.

## Scope

In scope:

- `decoder-gpu-video` gains `request_video_device(adapter)`: the device and queue of an adapter that reports H.264 Main profile decode, requested through `gpu-video`, or `Unsupported` with the reason. This keeps every call of `gpu-video` inside its backend crate (dependency rule 2).
- `pipeline` gains `create_graphics(window)`:
  1. creates a `wgpu` instance, and the window's surface when a window is given;
  2. lists the adapters, and takes the first that can present to the surface and gives a device through `request_video_device`;
  3. otherwise asks `wgpu` for the best adapter that can present to the surface, preferring a discrete GPU, and requests a plain device;
  4. logs the adapter's name and whether it decodes video, and each adapter it passed over with the reason.
- `GraphicsError`: no adapter can present to the window, or the device request failed. The text comes from `wgpu` and holds no private value.
- The `gpu-video` pin enters the workspace manifest, as approved.

Out of scope:

- The decoder of `decoder-gpu-video` (T57). Backend selection (T55).

## Design

- `pipeline` takes the window as `wgpu::SurfaceTarget`, so it needs no `winit` dependency. The window is the caller's.
- An adapter is skipped when `wgpu` reports that it cannot present to the surface. Without a window, no adapter is skipped for that reason.
- The `gpu-video` step sits behind the Cargo feature `gpu-video` of `pipeline`, on by default. T55 adds the features of the other backends.

## Done when

- Tests: `request_video_device` refuses an adapter of the `noop` backend with the reason; `create_graphics` without a window gives a context whose adapter decodes video through `gpu-video`. The second runs on a GPU with Vulkan Video and is ignored by default.
- The ignored test passes on the Windows development machine, and picks the GPU that has all four Vulkan Video extensions.
- The checks pass on Windows and on Linux.

## Checks

The four commands of the workspace, on Windows and in WSL, and `cargo test -p seriousx-pipeline --locked -- --ignored` on Windows.
