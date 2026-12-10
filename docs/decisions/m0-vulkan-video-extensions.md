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

Pending. The owner must run `vulkaninfo` on the Linux target machine (task T4 in [Phase 1](../../tasks/task_phase_1.md)).
