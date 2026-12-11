# T131: Software renderer backend

## Source

- Phase document: [Phase 10](../tasks/task_phase_10.md). [Record of T130](../docs/decisions/m9-software-rendering.md): the `wgpu` renderer on `wgpu`'s software adapter; forced software rendering also needs a decoder that gives pictures in memory, as the owner chose.

## Behaviour

- **Backend.** `SoftwareRendererBackend`, named `software`, in `renderer-wgpu`: the `wgpu` renderer, refused with a reason on an adapter that is not a software (CPU) one. In the candidate list after `wgpu`, taken only when named, so the selection without an override is unchanged.
- **GPU context.** `create_graphics` takes whether the software renderer is named; then it asks `wgpu` for the fallback adapter, without trying a video device, and fails with its reason when there is none.
- **Choice.** `--renderer software`, or "software" in the settings window's renderer list, which now lists every renderer of the build. The settings window refuses "software" with the `gpu-video` decoder: "The software renderer needs a decoder that gives pictures in memory, which the GPU decoder does not." With "Automatic" as the decoder, a session finds no decoder until T129, and says so as any failed selection does.
- `play --decoder=test-pattern --renderer=software` shows the test pattern drawn in software.

## Units of work

1. **Renderer.** The backend, the candidate, `create_graphics`'s choice, `renderer_choices`, the settings check, the call in `play.rs`. Tests: the backend's name, its refusal on a GPU that is not a software one (the test device), the candidate is override-only, the settings refusal. An ignored test that creates the software context and draws one picture, run on Windows. Done when the checks pass on Windows and Linux.
2. **Documents.** `docs/features.md` (Backend selection, Settings window).

## Done when

- The checks pass; the ignored test passes on Windows; `play --decoder=test-pattern --renderer=software --verbose` logs the software adapter and shows the pattern.
