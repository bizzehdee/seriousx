# T72: Decision record for the gamepad library

## Source

- Phase document: [Phase 7](../tasks/task_phase_7.md).
- [Stack](../docs/stack.md): "SDL3 gamepad subsystem … Use `gilrs` instead if SDL3 conflicts with `winit`."
- The reference's gamepad handling: `src/input/gamepad.ts`, `src/channel/input.ts`, `src/channel/input/packet.ts` and `queue.ts`, `src/channel/control.ts` at commit `a6511a64`.

## Scope

In scope:

- The current releases of the SDL3 bindings and of `gilrs`: version, licence, maintenance, advisories, the size of the tree, the native libraries and tools each needs, and what each offers for rumble.
- What the reference sends and receives on the input channel, as far as the choice needs it.
- What the two development machines have.

Out of scope:

- Adding a crate or installing a tool. The packet format itself (T74).

## Done when

- The record exists, and every statement in it names its evidence or is marked unverified.
- The advisory query and the newly fetched reference files are archived and indexed.
