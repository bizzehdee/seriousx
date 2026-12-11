# T140: An option for the scaling filter

## Source

- Phase document: [Phase 10](../tasks/task_phase_10.md). [The scaling filter record](../docs/decisions/m9-scaling-filter.md) and the owner's choices on 2026-12-11:
  - The filters: bilinear, Catmull-Rom, FSR 1 and Lanczos-3, with FSR 1 offered twice, without and with its RCAS sharpening.
  - Lanczos-3 in one pass, as measured.
  - The wording: the setting "Scaling Filter" with the options "Bilinear", "Catmull-Rom", "FSR 1", "FSR 1 (sharpened)" and "Lanczos-3"; the key `[video] scaling_filter` and the flag `--scaling-filter`, with the values `bilinear`, `catmull-rom`, `fsr1`, `fsr1-sharpened` and `lanczos3`.
  - The default: bilinear, as today.

## Behaviour

- **Bilinear.** Unchanged.
- **Catmull-Rom.** The 9-tap form when the picture is drawn at its size or larger; the full form, with its kernel widened by the ratio, when it is drawn smaller.
- **FSR 1.** EASU on the luma plane, with the chroma plane sampled bilinearly, when the picture is drawn at its size or larger; Catmull-Rom when it is drawn smaller, since EASU only enlarges.
- **FSR 1 (sharpened).** As FSR 1, then RCAS (0.2 stops below the sharpest, AMD's default) in a second pass from a texture of the picture's drawn size, which the renderer keeps and remakes only when that size changes. Drawn smaller, Catmull-Rom without sharpening.
- **Lanczos-3.** One pass, its kernel widened by the ratio when drawn smaller.
- The filter applies to every renderer, the software one included, and to pictures from system memory and from the GPU.
- The settings window's choice applies from the next session, as the present mode does; `--scaling-filter` replaces the file's key for that run. The log names the filter with the decoder and renderer.

## Units of work

1. **Core.** `ScalingFilter`, beside `PresentMode`: the five values, bilinear the default.
2. **Renderer.** The shaders move from T139's test into `crates/renderer-wgpu/src/scaling.wgsl` and `rcas.wgsl`, in place of `nv12.wgsl`, with the drawn rectangle's origin added to the shader's parameters. `Nv12Painter` takes the filter, builds only the pipelines it needs, writes the parameters each draw, and keeps the RCAS texture. `WgpuRenderer`, `WgpuRendererBackend` and `SoftwareRendererBackend` take the filter. T139's test includes the renderer's shaders.
3. **Pipeline.** `select_renderer` takes the filter and passes it to the candidates.
4. **App.** `ScalingFilterSetting` in `config.rs` (`[video] scaling_filter`), the settings window's row, `config_edit`, `--scaling-filter` wherever `--present-mode` is, `PlayOptions`, and the log line.
5. **Docs.** `docs/features.md` (Scaling filter, Settings window), `docs/data.md` for the key, revision rows.

## Tests

- The file's names and the flag's, both ways; an unknown name refused.
- The settings window lists the five options in order, and saving one writes the key; the default writes none.
- The painter, on the test device, draws a uniform picture with each filter, larger and smaller, without a validation error; on a GPU (ignored), each filter gives the picture's colour on a uniform picture.
- Which pipeline each filter takes for enlarging and shrinking.

## Done when

- The tests and the Windows and WSL checks pass, and T139's measurement still runs.
- The owner's check, which is not the agent's: a live stream with each filter, and switching between them in the settings window.
