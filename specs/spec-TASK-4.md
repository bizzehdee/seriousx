# T4: Record of the Vulkan Video extensions on the Linux target machine

## Source

- Phase document: [Phase 1](../tasks/task_phase_1.md).
- Features served: [Video stream](../docs/features.md#video-stream). The check answers risk K5 in [Risks](../docs/risks.md) for the Linux target machine.

## Scope

In scope:

- Run `vulkaninfo` and `vulkaninfo --summary` on the Linux target machine, which is the Linux development machine.
- Fill the Linux section of `docs/decisions/m0-vulkan-video-extensions.md`.

Out of scope:

- Any test of `gpu-video` itself. Assumption A7 is verified in T63.
- Committing the full `vulkaninfo` output. It is about 190 KB of driver detail, and the record holds the lines that matter.

## Units of work

1. **Decision record.** Run `vulkaninfo` and `vulkaninfo --summary`. Replace the pending Linux section of `docs/decisions/m0-vulkan-video-extensions.md` with the date, the commands, the distribution, the Vulkan instance version, and for each device its name, type, driver and the presence or absence of each of the four extensions that [Stack](../docs/stack.md#notes) lists. State whether the GPU has a queue family that decodes H.264, the result (confirmed or gap), and what the result means for later milestones. Done when the section holds that content.

## Done when

- `docs/decisions/m0-vulkan-video-extensions.md` records, for every device that `vulkaninfo` reports on the Linux machine, whether each of the four required extensions is present.
