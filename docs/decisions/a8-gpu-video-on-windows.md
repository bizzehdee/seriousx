# A8: `gpu-video` on the Windows target machine

Checked on 2026-12-11 on the Windows target machine by the code agent, at commit `63c2771` (T85 in [Phase 9](https://github.com/bizzehdee/seriousx/milestone/9)). Earlier results from the same machine are cited with the task that observed them.

Assumption A8 in [Risks](../risks.md): "`gpu-video` works on the Windows target with the installed GPU driver."

## GPUs and drivers

Read with `vulkaninfo --summary` on 2026-12-11.

| GPU | Driver | Vulkan API |
|---|---|---|
| Intel Arc Pro 140T (16GB) | Intel 101.8804 | 1.4.348 |
| NVIDIA RTX PRO 500 Blackwell Generation Laptop GPU | NVIDIA 597.34 | 1.4.329 |

The drivers are the ones of the [M0 record](m0-vulkan-video-extensions.md#windows-target-machine) of 2026-12-10, so the results of M4 below were observed with the installed drivers.

## Results

| Check | When | Observed |
|---|---|---|
| The ignored test `on_a_gpu_with_vulkan_video_the_context_decodes_video` (`crates/pipeline/src/graphics.rs`) | 2026-12-11 | Passed: `create_graphics` gives a context whose device decodes H.264. |
| The ignored test `colours_come_out_as_bt709_rgb_with_black_bars` (`crates/renderer-wgpu/src/nv12_painter.rs`) | 2026-12-11 | Passed. |
| `seriousx play --decoder=test-pattern --verbose`, stopped by `timeout` after 8 seconds | 2026-12-11 | The log shows the Intel GPU "passed over for video decode" with the reason "the adapter has no Vulkan Video support", then "GPU selected" with the NVIDIA GPU and `video_decode=true`. No error or warning was logged. |
| The recorded-stream test with the owner's two recordings | 2026-12-10, [T57](https://github.com/bizzehdee/seriousx/issues/57) | 578 of 578 and 2,422 of 2,676 frames decoded on the NVIDIA GPU, about 1.4 ms of CPU time per frame, no frame held. The second recording stops at a frame missing from the file. |
| A live session with `seriousx play` | 2026-12-10, [T59](https://github.com/bizzehdee/seriousx/issues/59) | The owner reported: "It shows the console". |

## Result

**A8 holds on the Windows target machine, on the NVIDIA GPU.** `gpu-video` decodes the console's stream there with the installed driver, and the client selects that GPU itself.

The Intel GPU of the same machine cannot decode through `gpu-video`: its driver lacks `VK_KHR_video_maintenance1` (M0 record). The client passes it over, as T86 requires.

## Not verified

- The recorded-stream test was not run again on 2026-12-11: no recording is on the machine, and making one needs the console. The figures above are from T57.
- A live session with the current build. The Windows acceptance runs are T87.
- A Windows machine whose only GPU cannot decode through `gpu-video`, such as one with only this Intel GPU and driver. On such a machine `play` has no live decoder. The FFmpeg fallback decoder, the plan for that case in [Risks](../risks.md), is not built.
