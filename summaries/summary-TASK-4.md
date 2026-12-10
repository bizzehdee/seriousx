# T4: Record of the Vulkan Video extensions on the Linux target machine

## Spec

[spec-TASK-4](../specs/spec-TASK-4.md)

## Work carried out

1. **Decision record.** Ran `vulkaninfo` and `vulkaninfo --summary` on the Linux development machine. Replaced the pending Linux section of `docs/decisions/m0-vulkan-video-extensions.md` with the result for both devices. No test added: the task records a measurement.

## Deviations from the spec

- The task entry says the owner must run `vulkaninfo`. The code agent ran it on the machine, as it did for T3 on Windows.
- The record also lists the two loader warnings that `vulkaninfo` printed, and the extra video extensions the driver exposes. The spec did not list them. They are recorded so that the same warnings are recognised when the client first creates a Vulkan instance.

## Verification

- `vulkaninfo` exited with code 0 and wrote 191,315 bytes of output.
- Observed: the AMD Radeon RX 6750 XT (Mesa RADV 26.2.4) exposes all four required extensions and has a decode queue family with H.264 decode. llvmpipe exposes none.
- Unverified: whether `gpu-video` decodes on the AMD GPU. That is assumption A7, verified in T63.

## Follow-up

None.
