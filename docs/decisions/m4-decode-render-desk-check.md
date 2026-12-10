# A7 desk check: `gpu-video` 0.5.0, `wgpu`, `winit` and `egui`

Checked on 2026-12-10 by reading the releases' source in the `cargo` registry cache and by resolving them in a copy of the workspace outside the repository. `cargo check` ran there on Windows and on Linux (WSL). No frame was decoded, no window was opened and no request was sent to a console. The check on the Linux target machine is task T63.

Assumption in [Risks](../risks.md):

- A7: "`gpu-video` returns each frame immediately. It contains a frame sorter that could hold frames."

## The crates

| Crate | Newest release | Licence | Minimum Rust | Evidence |
|---|---|---|---|---|
| `gpu-video` | 0.5.0, 2026-11-10 | MIT | 1.85 | `cargo info`, crates.io API, the crate's `LICENSE` |
| `wgpu` | 31.0.1, 2026-12-05. The newest 30 release is 30.0.2, 2026-11-12. | MIT OR Apache-2.0 | 1.87 | `cargo info`, crates.io API |
| `winit` | 0.31.0-beta.5, 2026-12-08, a beta. The newest stable release is 0.30.13, 2026-03-02. | Apache-2.0 | 1.88 for the beta | `cargo info`, crates.io API |
| `egui`, `egui-wgpu`, `egui-winit` | 0.38.0, 2026-12-01 | MIT OR Apache-2.0 | 1.95 | `cargo info`, crates.io API |

The workspace uses Rust 1.100. Every licence above is compatible with `GPL-3.0-or-later`.

`gpu-video` lives in the repository `software-mansion/smelter`, in the folder `gpu-video`. The repository is not archived, had its last push on 2026-12-09, and has six or more contributors. The five newest commits that touch the folder are dated 2026-11-20 to 2026-12-03 (GitHub API). The crate was named `vk-video` before.

## Versions that work together

| Crate | Requires | Evidence |
|---|---|---|
| `gpu-video` 0.5.0 | `wgpu` ^30.0.0 | crate manifest |
| `egui-wgpu` 0.38.0 | `wgpu` ^30.0, `winit` ^0.30.13 | crates.io API |
| `egui-winit` 0.38.0 | `winit` ^0.30.13 | crates.io API |

So the set is `wgpu` 30, not 31, and `winit` 0.30, not the 0.31 beta. `gpu-video` hands out `wgpu` types, so a second `wgpu` version in the tree would not work with it.

**Recommendation.** These lines need the owner's approval:

```toml
gpu-video = { version = "=0.5.0" }
wgpu = { version = "=30.0.2", default-features = false, features = ["std", "parking_lot", "vulkan", "dx12", "wgsl"] }
winit = { version = "=0.30.13", default-features = false, features = ["rwh_06", "x11", "wayland", "wayland-dlopen", "wayland-csd-adwaita-notitle"] }
egui = { version = "=0.38.0" }
egui-wgpu = { version = "=0.38.0", default-features = false }
egui-winit = { version = "=0.38.0", default-features = false }
```

- `wgpu` without its default features leaves out the Metal, OpenGL and browser backends. `vulkan` is the backend `gpu-video` needs. `dx12` is for a Windows machine whose driver has no Vulkan Video.
- `winit` without its default features: see [Advisories](#advisories).
- The three `egui` crates are for the overlay of T62. `egui-winit` without its default features leaves out the clipboard and the opening of links, which the overlay does not need.

**Approved.** The owner approved all six lines on 2026-12-10, with the `winit` features above, so a Wayland title bar shows no title text. Each line enters the workspace with the task that first uses it, because `cargo` warns about a workspace dependency that no crate uses.

The owner decided on the same day:

- `core` depends on `wgpu` and names its types in `GpuTexture` and `GraphicsContext`. Every crate that depends on `core` then compiles `wgpu`.
- The window, the renderer and the GPU decoder are tried on the Windows development machine first. The Linux target machine follows in T63 and T64.

Measured when `wgpu` entered `core` (T48): 59 entries added to `Cargo.lock`, none removed; 46 of them are built on Windows and 35 on Linux.

## Size of the dependency tree

Measured with `cargo generate-lockfile` and `cargo tree` in a copy of the workspace at commit `6e342ab`. "Built" counts the added packages that `cargo tree` lists for that target; the others belong to targets or features that the build does not use. See the learning [A lock file counts packages that are never built](../../.learnings/cargo-lock-counts-unbuilt-packages.md).

| Set | Entries added to `Cargo.lock` | Built on Windows | Built on Linux |
|---|---|---|---|
| `gpu-video`, `wgpu`, `winit` with the features above | 160 | 60 | 84 |
| The same and the three `egui` crates | 192 | 91 | 114 |

No existing entry changes. With the default features of `winit` the first set is 164 entries, 60 built on Windows and 88 on Linux.

Licences of the 192 added packages, from `cargo metadata`: MIT, Apache-2.0, Zlib, ISC, BSD-2-Clause, BSD-3-Clause, Unicode-3.0, or a choice that includes one of them. `self_cell` is `Apache-2.0 OR GPL-2.0-only`; the Apache-2.0 choice applies.

Native code in the tree:

- `vk-mem` 0.4.0 compiles a C++ library that it carries in its `vendor` folder. The build machine needs a C++ compiler. Both development machines have one.
- `winit` loads the X11 and Wayland libraries at run time (`x11-dl`, and `wayland-dlopen`). The build does not need their development packages: `cargo check` passed in WSL, which has no `pkg-config`.

Not verified: linking a binary that uses these crates on Linux. Only `cargo check` ran.

## Advisories

The [OSV query](../../research/sources/osv-m4-render-tree-2026-12-10.json) covers every added package, in two sets.

- With the default features of `winit`: one result, `RUSTSEC-2026-0192`, "`ttf-parser` is unmaintained". It is a notice, not a vulnerability. `ttf-parser` 0.25.1 comes in on Linux only, through `winit`'s default feature `wayland-csd-adwaita`, which draws the text of the title bar on a Wayland desktop that draws no window frame itself.
- With the features recommended above, and the three `egui` crates: no result for any of the 192 packages. `wayland-csd-adwaita-notitle` draws the same title bar without the text, and `ttf-parser` leaves the tree.

The cost of the recommendation is that the title bar shows no title on such a desktop, for example GNOME on Wayland. The secure option is the default here; the title text is the owner's decision.

## Unsafe code

`gpu-video` contains 289 occurrences of `unsafe` in 36 files, 165 of them in its Vulkan backend. It calls Vulkan through `ash`. This is expected for the crate's purpose and was not reviewed line by line. In the workspace only the backend crates may contain unsafe code, and no code of our own needs any for the calls below.

## How the device is created and the adapter selected

[Stack](../stack.md) said that `gpu-video` creates the `wgpu` device itself. Release 0.5.0 changed this (its `CHANGELOG.md`, "New wgpu-based initialization"):

1. The caller creates the `wgpu::Instance` and lists the adapters with `enumerate_adapters`.
2. `VideoAdapterExt::video_adapter_info` on a `wgpu::Adapter` returns `None` when the adapter has no video support. Otherwise it returns the decode capabilities: for each H.264 profile the smallest and largest picture size and the highest level (`src/adapter/wgpu_api.rs`, `src/capabilities.rs`).
3. `VideoAdapterExt::request_device_with_video_support` replaces `wgpu::Adapter::request_device`. It creates the Vulkan device with the video extensions and wraps it as a `wgpu::Device` and `wgpu::Queue` (`src/backends/vulkan/vulkan_device/wgpu_api.rs`). It adds the `wgpu` features `TEXTURE_FORMAT_NV12` and `TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES`.
4. `VideoDeviceExt::video` on that device gives the `VideoDevice`, which creates the decoder.

Consequences for the design in [Architecture](../architecture.md):

- The adapter selection is ours. `pipeline` lists the adapters and takes the first one that reports H.264 decode for the Main profile and can present to the window's surface. An adapter that lacks `VK_KHR_video_maintenance1` reports no video support (`REQUIRED_EXTENSIONS` in `src/backends/vulkan/vulkan_adapter.rs`), so the first GPU of the Windows development machine in the [M0 record](m0-vulkan-video-extensions.md) is passed over without special handling.
- The device must still be requested through `gpu-video` when `gpu-video` is to decode. So `pipeline` creates the `GraphicsContext` before it probes the backends, as the architecture says.
- When no adapter reports video support, `pipeline` requests a plain `wgpu` device.

Required extensions, from the same file: `VK_KHR_video_queue` and `VK_KHR_video_maintenance1`, and for decode `VK_KHR_video_decode_queue`. This agrees with [Stack](../stack.md).

## The decoder

`VideoDevice::create_wgpu_textures_decoder_h264(&queue, DecoderParameters, callback)` returns a `WgpuTexturesDecoderH264`. Each decoded frame reaches the callback as a `VideoTexture`: one NV12 `wgpu` texture or one texture for each plane, with a view for each plane (`src/video_texture.rs`). The frame also carries its `pts`, colour space and colour range.

- Input is Annex B by default, which is what `seriousx record` writes.
- On the Vulkan backend the callback runs on the thread that calls `decode`, before `decode` returns (`src/backends/vulkan/vulkan_decoder/decoders_h264.rs`).
- `DecoderParameters::max_in_flight_submissions` defaults to 3. `decode` blocks only when that many submissions are unfinished.
- `DecoderEvent::SignalDataLoss` tells the decoder that data was lost. With `CorruptedStateHandling::Strict`, the default, every later frame is an error until an IDR picture arrives. This is the hook for the recovery path of T61.
- H.265 and AV1 decode are not supported.

## Frame delay (A7)

Two places in `gpu-video` can hold a frame.

**The frame sorter** (`src/frame_sorter.rs`). It has no setting. It holds as many frames as `max_num_reorder_frames`, and passes an IDR picture and everything before it at once. The value comes from the stream's sequence parameter set (`calculate_max_num_reorder_frames` in `src/backends/vulkan/vulkan_decoder/session_resources.rs`):

- from `bitstream_restriction` in the VUI, when the stream has it;
- else 0 for the Baseline profile;
- else the size of the decoded picture buffer for the level, divided by the picture size.

Both recordings of the owner's console (`seriousx record`, 2026-12-10) carry `bitstream_restriction` with `max_num_reorder_frames` 0 and `max_dec_frame_buffering` 1, read with a script from the sequence parameter sets in the files. So the sorter holds nothing for this stream.

Without that field the fallback would apply: Main profile, level 5.1, 2560 by 1440 gives 184,320 / 14,400 = 12 frames, about 200 ms at 60 frames per second. The field is the console's choice. T57 must log the value the decoder would use, so that a change shows.

**The parser** (`src/parser/au_splitter.rs`). It decides that a picture is complete when the first slice of the next picture arrives. A caller that only calls `decode` therefore gets each frame one frame late, about 16 ms at 60 frames per second. `DecoderEvent::SignalFrameEnd` ends the picture at once. The transport delivers whole pictures, so the decoder backend sends `SignalFrameEnd` after each one.

**Result.** A7 holds at the desk for the recorded stream, on the condition that the backend sends `SignalFrameEnd` after each picture. No configuration or bypass of the sorter is needed. Not verified: the delay measured on a GPU, which is T63.

**Measured on Windows** (T57, 2026-12-10): on the NVIDIA GPU of the development machine, each frame of both recordings gave its picture before the next frame was submitted, with `SignalFrameEnd` after each frame. The Linux target machine is T63.

**Measured on Linux** (T63, 2026-12-10): on the AMD Radeon RX 6750 XT (Mesa RADV 26.2.4) of the Linux machine, with a new recording of 1,292 frames made there. The recording changes picture size twice at its start: 2560 by 1440 for frames 0 and 1, 1280 by 720 for frames 2 to 12, and 2560 by 1440 from frame 13, read from its sequence parameter sets. The test assumes one size, so on the whole file it failed at the second size change (bug B5), after decoding both sizes without an error. On a copy that starts at frame 13, an IDR picture, all 1,279 frames gave their picture before the next frame was submitted: 2.82 s in all, 2.20 ms each, no keyframe requests. Two live sessions on the same machine, of 2,075 and 20,463 frames, never logged the decoder's warning that it held a frame. So A7 holds on a GPU on both target machines.

## What the desk cannot show

- Whether a driver accepts the stream. The sequence parameter set says level 5.1; the SDP says 4.2. `gpu-video` takes the level from the sequence parameter set and the adapter reports its highest level. Not verified on any GPU.
- A decoder fault on new NVIDIA GPUs. Issue 2356 of the repository reports wrong pictures on an RTX 5070 Ti, fixed in pull request 2357, merged on 2026-12-02. Release 0.5.0 is older and does not contain the fix. The issue names a stream with `cabac_zero_words` or several slices in a picture as the trigger; the recorded stream has one slice in a picture. Not verified whether the owner's GPUs are affected.
  - Found on 2026-12-10, in the log of `seriousx play`: the NVIDIA GPU of the Windows development machine is of the Blackwell generation, the generation of the issue.
  - Both recordings use CABAC (`entropy_coding_mode_flag` 1), and none of their 3,254 slices ends in `cabac_zero_words`. With one slice in each picture, neither trigger that the issue names is in the stream. Not verified on the GPU: T57 decodes the recordings there.
  - T57 decoded both recordings on that GPU without a wrong frame reported by `gpu-video`. Whether a picture was right is not checked: nothing compares the pixels.
- Whether the WSL machine can decode. It is expected to have no Vulkan Video, so the GPU decoder cannot be tested there.
