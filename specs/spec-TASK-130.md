# T130: Decision record for software rendering

## Source

- Phase document: [Phase 10](../tasks/task_phase_10.md). The owner asked for an option that forces software rendering.

## Scope

- What `wgpu` 30.0.2, already in the build, offers: `RequestAdapterOptions::force_fallback_adapter`, and the software adapters each target machine has, read with a throwaway probe on Windows and from the M0 record for Linux.
- What a software adapter means for the decoders, and the owner's choice of how forced software rendering works.
- The record `docs/decisions/m9-software-rendering.md`.

## Done when

- The record names the renderer, its adapters on both machines, what it needs of the decoder, and the owner's choice.
