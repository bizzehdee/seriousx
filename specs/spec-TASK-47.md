# T47: Decision record for the current `gpu-video`, `wgpu` and `winit` releases

## Source

- Phase document: [Phase 5](../tasks/task_phase_5.md).
- Assumption A7 in [Risks](../docs/risks.md).
- The stack choice in [Stack](../docs/stack.md): decode with `gpu-video`, render with `wgpu`, window with `winit`, overlay with `egui`.
- The Vulkan record of M0: [Vulkan Video extensions](../docs/decisions/m0-vulkan-video-extensions.md).

## Scope

In scope:

- A decision record with the current release of `gpu-video`, `wgpu`, `winit` and the three `egui` crates: version, licence, maintenance state, advisories, and the size of the dependency tree, measured in a copy of the workspace.
- Which versions of these crates work together.
- How `gpu-video` creates the device and selects the adapter, read from the release's own source.
- How its frame sorter decides to hold a frame, read from the release's own source, and what the recorded stream of the owner's console makes it do. This is the desk check for A7.
- The matching notes in `docs/risks.md` and `docs/stack.md`.

Out of scope:

- Adding any of these crates to the workspace. The owner approves a dependency first.
- Any code in the workspace. Any decode on a GPU. Any request to the console.

## Done when

- The record exists, and every statement in it names its evidence or is marked unverified.
- The advisory query is archived and indexed in `research/`.
- A7 in `docs/risks.md` states the result of the desk check and what only the target machine can show.

## Checks

A record has no test. The check is that each figure in the record can be produced again with the command the record names.
