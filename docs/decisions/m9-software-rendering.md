# M9: Software rendering

Researched on 2026-12-11 by the code agent, for T130 in [Phase 10](https://github.com/bizzehdee/seriousx/milestone/10). The owner chose how forced software rendering works the same day.

## What `wgpu` offers

`wgpu` 30.0.2 asks for a software adapter with `RequestAdapterOptions::force_fallback_adapter`: "only a fallback adapter can be returned. This is generally a 'software' implementation on the system" (`wgpu-types` 30.0.2, `src/adapter.rs`). The renderer then runs unchanged on that adapter. No new dependency and no new feature of `wgpu` is needed: the workspace already builds the `vulkan` and `dx12` backends.

## The software adapters of the target machines

| Machine | Adapter | Backend | Source |
|---|---|---|---|
| Windows | Microsoft Basic Render Driver (WARP), device type `Cpu` | DirectX 12 | A throwaway probe on 2026-12-11 listed it among the adapters, and `force_fallback_adapter` returned it. |
| Linux | llvmpipe (LLVM 22.1.2), device type CPU | Vulkan | The [M0 record](m0-vulkan-video-extensions.md#linux-target-machine); not requested through `wgpu` on that machine. |

## What it means for the decoders

A software adapter has no Vulkan Video: llvmpipe exposes none of the video extensions (M0 record), and WARP is a DirectX 12 adapter. So `gpu-video` cannot decode on the device that the software renderer draws with, and pictures decoded on another GPU would need a copy through memory to reach it.

## The owner's choice

**Forced software rendering also needs a decoder that gives pictures in memory**: the test pattern now, and the software decoder of T128 and T129 later. The settings window refuses the GPU decoder with the software renderer, with the reason. Decoding on a GPU and copying each picture to the software renderer was not chosen: it needs two devices and a copy of each frame.

## What T131 must do

- A renderer named `software`, taken only when named: the `wgpu` renderer on the adapter of `force_fallback_adapter`, refused on any other adapter.
- The GPU context of a session that names it is created on the software adapter, without trying a video device.
- The settings window offers it, and refuses it with the GPU decoder.

## Not verified

- llvmpipe through `wgpu` on the Linux target machine, and how fast either adapter draws a 2560 by 1440 picture at 60 frames per second.
