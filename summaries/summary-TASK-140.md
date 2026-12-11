# T140: An option for the scaling filter

## Spec

[spec-TASK-140](../specs/spec-TASK-140.md)

## Work carried out

1. **Core.** `ScalingFilter` (`crates/core/src/scaling_filter.rs`): bilinear, Catmull-Rom, FSR 1, FSR 1 sharpened and Lanczos-3, bilinear the default.
2. **Renderer.** T139's shaders moved into `crates/renderer-wgpu/src/scaling.wgsl` and `rcas.wgsl`, in place of `nv12.wgsl`, with the drawn rectangle's origin in their parameters. `Nv12Painter` takes the filter, builds a pipeline for enlarging and one for shrinking (Catmull-Rom's 9-tap and full forms; EASU and the full Catmull-Rom), writes the shader's parameters before each draw, and for "FSR 1 (sharpened)" draws EASU into a texture of the drawn size, kept until that size changes, then RCAS into the target. `WgpuRenderer` and both renderer backends take the filter; T139's measurement includes the renderer's shaders.
3. **Pipeline.** `select_renderer` takes the filter.
4. **App.** `ScalingFilterSetting` and `[video] scaling_filter` in `config.rs`; the settings window's "Scaling Filter" row with the owner's names; `config_edit` writes the key, and none for the default; `--scaling-filter` of `play`; `PlayOptions.scaling_filter`, set by a save for the next session; the log line names the filter.
5. **Docs.** `docs/features.md` (Scaling filter, Settings window), `docs/data.md`, `NOTICE` (the shaders' new paths).

## Deviations from the spec

- The spec said the choice applies from the next session "as the present mode does". The present mode applies from the next start of the client; the scaling filter applies from the next session, because a save sets it in the next session's options.
- `Nv12Painter::draw` and `draw_gpu_picture` now take the device and queue, and `clear` no longer takes the target's size, since the painter writes its parameters and may make the RCAS texture.

## Verification

- New tests: the file's and the flag's names both ways and refusals; the settings window's names in order; saving writes the key and the default writes none; each filter's pipelines; when a picture enlarges; the rounding of the drawn size; every filter, larger and smaller, from memory and from the GPU, passes validation on the test device.
- On the NVIDIA GPU: the ignored colour test passed for every filter at the same size, larger and smaller (BT.709 colours inside the picture, black bars beside it).
- Windows checks passed (627 tests); WSL checks passed (651 tests). T139's measurement ran again with the renderer's shaders, with the same times.
- `seriousx play --decoder test-pattern --scaling-filter fsr1-sharpened` and `lanczos3` ran 8 seconds each on the Windows target machine; the log named the filter and showed no GPU error.

## Not verified

- A live stream with each filter, and changing it in the settings window: the owner's check.
- The Linux target machine.
- How the filters look on the test pattern or a stream: the agent did not watch the window.

## Follow-up

None.
