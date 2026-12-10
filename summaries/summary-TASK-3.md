# T3: Record of the Vulkan Video extensions on the Windows target machine

## Spec

[spec-TASK-3](../specs/spec-TASK-3.md)

## Work carried out

1. **Decision record.** Ran `vulkaninfo` and `vulkaninfo --summary` on the Windows development machine. Added `docs/decisions/m0-vulkan-video-extensions.md` with the result for both GPUs and a pending section for the Linux target machine. No test added: the task records a measurement.

## Deviations from the spec

- The record also notes one loader error that `vulkaninfo` printed, about a missing manifest file of an Epic Online Services overlay layer. The spec did not list it. It is recorded so that the same message is recognised when the client first creates a Vulkan instance.

## Verification

- `vulkaninfo` exited with code 0 and wrote 236,507 bytes of output.
- Observed: the NVIDIA RTX PRO 500 GPU (driver 597.34) exposes all four required extensions. The Intel Arc Pro 140T GPU (driver 101.8804) exposes three and lacks `VK_KHR_video_maintenance1`.
- Unverified: whether `gpu-video` works on either GPU. That is assumption A8, verified in M8.

## Follow-up

- T4: record the same check for the Linux target machine. The owner must run `vulkaninfo` there.
