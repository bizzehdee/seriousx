# Stack

The client is written in Rust. One crate is selected per layer. Versions were correct on 10 December 2026. Check the current version of each crate before you add it.

| Layer | Crate | Reason |
|---|---|---|
| Runtime and HTTP | `tokio`, `reqwest` | API calls for sign-in and signalling. |
| Sign-in | [`xal`](https://docs.rs/xal) 0.1.3 | Xbox authentication library for Rust. Covers the token chain up to the XSTS token. |
| Credential storage | `keyring` | Secret Service on Linux, Credential Manager on Windows, Keychain on macOS. |
| Signalling | Own crate | No maintained Rust crate exists. Port the logic from `xbox-xcloud-player`. |
| Transport (WebRTC) | [`str0m`](https://docs.rs/crate/str0m/latest) | Sans-IO design. No internal threads or queues, so the client controls all timing. Supports data channels with a fixed ID and a custom protocol string. |
| Video decode | [`gpu-video`](https://docs.rs/crate/gpu-video/latest) 0.5.0 | H.264 decode through Vulkan Video. Returns frames as `wgpu` textures in NV12 format. Frames stay in GPU memory. |
| Render | `wgpu` on its Vulkan backend | Required by `gpu-video`. Also supports DirectX 12, Metal and OpenGL for future fallbacks. |
| Window | `winit` | Standard window crate for `wgpu` and `egui`. |
| UI | `egui` | Sign-in screen, console picker, overlay. |
| Audio | `opus`, `cpal` | Opus decode and audio output on all platforms. |
| Gamepad | SDL3 gamepad subsystem | Gamepad state and rumble on all platforms. Use `gilrs` instead if SDL3 conflicts with `winit`. |

## Notes

- `gpu-video` was named `vk-video` before. The old crate name is deprecated.
- `gpu-video` creates the `wgpu` device itself. See [Architecture](architecture.md#backend-selection-and-fallback).
- `gpu-video` requires these Vulkan extensions from the GPU driver: `VK_KHR_video_queue`, `VK_KHR_video_maintenance1`, `VK_KHR_video_decode_queue`, `VK_KHR_video_decode_h264`.
- `str0m` was selected for low added delay, not for throughput. A Remote Play stream is small compared with the capacity of every Rust WebRTC library. Keep the transport behind a trait so that the library can be replaced.

## Hosting

Not applicable. The client is a desktop program and has no server component.

## Open questions

None.

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-12-10 | Created | The crate selected for each layer, taken from the owner's handover. |
