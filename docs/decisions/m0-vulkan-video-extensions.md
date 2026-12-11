# M0: Vulkan Video extensions on the target machines

`gpu-video` needs four Vulkan extensions from the GPU driver (see [Stack](../stack.md#notes)). This file records which GPUs on each target machine expose them. It answers risk K5 in [Risks](../risks.md).

## Windows target machine

Checked on 2026-12-10 with `vulkaninfo` and `vulkaninfo --summary`, run on the machine by the code agent. Vulkan instance version: 1.4.321.

| GPU | Type | Driver | `VK_KHR_video_queue` | `VK_KHR_video_maintenance1` | `VK_KHR_video_decode_queue` | `VK_KHR_video_decode_h264` |
|---|---|---|---|---|---|---|
| Intel Arc Pro 140T (16GB) | integrated | Intel 101.8804 | revision 8 | absent | revision 7 | revision 8 |
| NVIDIA RTX PRO 500 Blackwell Generation Laptop GPU | discrete | NVIDIA 597.34 | revision 8 | revision 1 | revision 8 | revision 9 |

`vulkaninfo` lists the Intel GPU two times, as GPU0 and GPU2, with the same values.

**Result: confirmed on the NVIDIA GPU. Gap on the Intel GPU.** The Intel driver does not expose `VK_KHR_video_maintenance1`.

What this means for later milestones:

- On this machine the Vulkan Video decoder must run on the NVIDIA GPU. The Intel GPU is enumerated first, so the client cannot take the first adapter.
- Whether `gpu-video` selects a capable adapter itself, and whether it fails without `VK_KHR_video_maintenance1`, is not verified. Verify both in M4 with assumption A7, and on Windows in M8 with assumption A8.
- A Windows machine that has only this Intel GPU and driver is a candidate for the FFmpeg fallback decoder.

`vulkaninfo` also printed one loader error: the manifest of an Epic Online Services overlay layer is registered but its JSON file is missing. The run still exited with code 0. The error comes from the machine's layer registry, not from a GPU driver.

## Linux target machine

Checked on 2026-12-10 with `vulkaninfo` and `vulkaninfo --summary`, run on the machine by the code agent (task T4 in [Phase 1](https://github.com/bizzehdee/seriousx/milestone/1)). System: Ubuntu 26.04.1 LTS. Vulkan instance version: 1.4.341.

| Device | Type | Driver | `VK_KHR_video_queue` | `VK_KHR_video_maintenance1` | `VK_KHR_video_decode_queue` | `VK_KHR_video_decode_h264` |
|---|---|---|---|---|---|---|
| AMD Radeon RX 6750 XT (RADV NAVI22) | discrete | Mesa RADV 26.2.4 | revision 8 | revision 1 | revision 8 | revision 9 |
| llvmpipe (LLVM 22.1.2) | CPU | Mesa llvmpipe 26.2.4 | absent | absent | absent | absent |

The AMD GPU has a queue family whose only flag is `QUEUE_VIDEO_DECODE_BIT_KHR`, and its codec operations include `VIDEO_CODEC_OPERATION_DECODE_H264_BIT_KHR`. The driver also exposes `VK_KHR_video_maintenance2`, `VK_KHR_video_decode_h265` and `VK_KHR_video_decode_av1`, which the client does not need.

**Result: confirmed on the AMD GPU.** llvmpipe is a software renderer and has no video extensions; it is not a decode target.

What this means for later milestones:

- The AMD GPU is enumerated first, so on this machine the first adapter can decode. Whether `gpu-video` decodes on it, and gives each frame at once, is assumption A7, verified in T63.

`vulkaninfo` printed two loader warnings: the driver of a selected device does not export `vkGetPhysicalDeviceDisplayPlanePropertiesKHR` and `vkGetPhysicalDeviceDisplayPropertiesKHR`. The warnings do not name the device. The run still exited with code 0. Both functions concern direct display output, which the client does not use.
