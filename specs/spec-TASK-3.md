# T3: Record of the Vulkan Video extensions on the Windows target machine

## Source

- Phase document: [Phase 1](../tasks/task_phase_1.md).
- Features served: [Video stream](../docs/features.md#video-stream). The check answers risk K5 in [Risks](../docs/risks.md) for the Windows target machine.

## Scope

In scope:

- Run `vulkaninfo` on the Windows development machine, which is the Windows target machine.
- One decision record for the result.

Out of scope:

- The Linux target machine (T4).
- Any test of `gpu-video` itself. Assumptions A7 and A8 are verified in M4 and M8.
- Committing the full `vulkaninfo` output. It is about 236 KB of driver detail, and the record holds the lines that matter.

## Units of work

1. **Decision record.** Run `vulkaninfo` and `vulkaninfo --summary`. Add `docs/decisions/m0-vulkan-video-extensions.md`. The file states the date, the commands, the Vulkan instance version, and for each GPU its name, type, driver version and the presence or absence of each of the four extensions that [Stack](../docs/stack.md#notes) lists. It states the result (confirmed or gap) and what the result means for later milestones. It has a section for the Linux target machine that says the result is pending T4. Done when the file exists with that content.

## Done when

- `docs/decisions/m0-vulkan-video-extensions.md` records, for every GPU that `vulkaninfo` reports on the Windows machine, whether each of the four required extensions is present.
