# T86: Adapter selection on Windows

## Source

- Phase document: [Phase 9](../tasks/task_phase_9.md).
- Feature served: [Video stream](../docs/features.md#video-stream). The task answers the M0 finding in [the M0 record](../docs/decisions/m0-vulkan-video-extensions.md): on the Windows target machine the Intel GPU is listed first and lacks `VK_KHR_video_maintenance1`, so the client cannot take the first adapter.

## Scope

In scope:

- Checking that `create_graphics` in `crates/pipeline/src/graphics.rs`, written in T54, already meets the task: it tries each adapter in turn through `request_video_device` and takes the first that gives a video device, before it falls back to `wgpu`'s own adapter choice.
- Observing the choice on the Windows target machine: the `--verbose` log of `seriousx play --decoder=test-pattern` must show the Intel GPU passed over for video decode and the NVIDIA GPU selected with `video_decode=true`.

Out of scope:

- A change to the selection, unless the check finds that it does not meet the task. Any such change is asked of the owner first.
- A machine with no adapter that decodes video.

## Units of work

1. **Check.** Read the selection code and run the test-pattern run with `--verbose`. Done when the log shows the choice above, or a gap is found and reported to the owner.

## Done when

- The log on the Windows target machine shows the decoder on the NVIDIA GPU and the Intel GPU passed over, with the reason.
- The workspace checks pass.
