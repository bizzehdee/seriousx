# Timing a frame on the GPU needs two `wgpu` features, on both devices

Established: 2026-12-12, with `wgpu` 30.0.2 and `gpu-video` 0.5.0 (T153).

`CommandEncoder::write_timestamp`, a timestamp between passes rather than in a pass's `timestamp_writes`, needs `Features::TIMESTAMP_QUERY_INSIDE_ENCODERS` as well as `Features::TIMESTAMP_QUERY` (the feature's documentation in `wgpu-types`). SeriousX's renderer draws a frame in more than one pass, with the UI's passes recorded by `egui-wgpu` into the same encoder, so it times the whole frame with `write_timestamp` before the first pass and after the last.

The client has two places that make a device, and both must ask for the features:

- `crates/pipeline/src/graphics.rs`, through `wgpu::DeviceDescriptor::required_features`;
- `crates/decoder-gpu-video/src/video_device.rs`, through `gpu-video`'s `VideoDeviceDescriptor::wgpu_features`, because `gpu-video` makes the device that it decodes on.

Each asks only for those the adapter offers (`adapter.features() & GPU_TIMER_FEATURES`), so a device is never refused for them.

Observed: on the Linux development machine (Vulkan), the renderer's ignored test `the_gpu_time_of_a_frame_comes_back` read 20 frames of a 1080p clear at about 37 µs each. Whether the Windows machine's adapter offers both features is unverified.

Also: `seriousx-pipeline`, and every crate that depends on it, cannot be checked for `x86_64-pc-windows-gnu` from Linux, because `vk-mem`'s build script needs `x86_64-w64-mingw32-g++`. `core`, `renderer-wgpu`, `input`, `controllers-native` and `process-figures` can.
