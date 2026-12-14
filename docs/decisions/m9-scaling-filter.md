# M9: The scaling filter

Researched on 2026-12-11 by the code agent, for T139 in [Phase 10](https://github.com/bizzehdee/seriousx/milestone/10). The owner asked for scaling "properly, rather than basic resizing", and whether a hardware way keeps the delay low. The owner chooses from this record which filters T140 offers.

## How the renderer scales today

`Nv12Painter` draws the picture in one render pass: its fragment shader samples the luma and chroma planes with a linear sampler and converts them to RGB (`crates/renderer-wgpu/src/nv12.wgsl`). So the picture is scaled with the GPU's bilinear filtering, with no mipmaps. That is cheap, soft when the picture is made larger, and loses detail when it is made smaller by more than half: each output pixel then reads 2×2 texels of a footprint that is wider.

## A hardware way

Every filter below runs on the GPU, in the renderer's draw, so none adds a copy to or from the processor or a wait on another queue. That is the hardware way that keeps the delay low.

The video processors of the GPU makers are the other hardware way:

- **Windows.** The Direct3D 11 video processor scales with Intel Video Super Resolution or NVIDIA RTX Video Super Resolution when the processor's extension asks for them; "whether it actually works or not depends on your hardware and the settings in your GPU driver's control panel" (mpv's `d3d11vpp` filter, `mpv-vf-d3d11vpp-excerpt-2026-12-11.rst`).
- **Linux.** VA-API's video processing has scaling modes `VA_FILTER_SCALING_DEFAULT`, `FAST`, `HQ` and `NL_ANAMORPHIC`, whose results each driver defines (`libva-va_vpp.h`).

`wgpu` reaches neither. Using one would need a Direct3D 11 or VA-API device beside the renderer's, a picture in that device's memory (the `gpu-video` decoder decodes with Vulkan Video), and a hand-over of each scaled picture to the renderer: a copy and a second queue per frame, on one system each, with results that change by driver. This record does not measure them.

## The filters

| Filter | Making larger | Making smaller | Passes | Licence |
|---|---|---|---|---|
| Bilinear (today) | Soft | Loses detail below half size | One | None needed |
| Catmull-Rom (bicubic) | Sharper than bilinear, "prone to ringing" (mpv) | Good, with the kernel widened by the ratio | One | None needed (a published formula) |
| Lanczos, three lobes | "Good balance between quality and performance" (mpv) | Good, with the kernel widened | One as measured; two if run one axis at a time | None needed |
| FSR 1 EASU (AMD) | Edge-adaptive, sharp edges, no ringing (clamped to the nearest 2×2 texels) | Not made for it: "1x to 4x area range" | One | MIT |
| FSR 1 EASU then RCAS | As EASU, then sharpened | Not made for it | Two, with a texture of the output's size between | MIT |
| NVIDIA Image Scaling | Directional scaling and sharpening | Not stated in its README; it has a sharpen-only mode without scaling | One compute pass | MIT |
| AMD CAS | Sharpening, with optional up-sampling | — | One compute pass | MIT |
| mpv's elliptical (EWA) Lanczos | "Very good quality", "relatively slow" | Not measured | One | — (an algorithm; mpv's code is not used) |

Sources: AMD's `ffx_fsr1.h` header notes (`GPUOpen-Effects/FidelityFX-FSR` at commit `a21ffb8f`, read in its repository), and NVIDIA's NIS README, AMD's CAS README, FSR 1's readme and licence, libva's scaling modes and mpv's scaler documentation, archived in `research/sources/t139-scaling-2026-12-11/`.

Not considered: FSR 2 and later, DLSS and XeSS, which need motion vectors and depth from a game's renderer that a video stream does not have.

### What each would need in the renderer

- **Catmull-Rom, Lanczos and EASU** fit in the renderer's one pass: each reads the two planes and writes RGB to the window, as bilinear does now. EASU, as measured, runs on the luma plane only and samples the chroma plane bilinearly; AMD's code runs on RGB, which the renderer has only after its colour conversion.
- **Catmull-Rom** is cheapest in its usual GPU form, 9 bilinear taps, which works for making larger only; making smaller needs the full form with the kernel widened by the ratio.
- **RCAS** reads the scaled picture's neighbours, so it needs EASU's output in a texture of the window's size first: a second pass on the same queue, and a write and a read of that texture each frame.
- **NVIDIA Image Scaling and CAS** are compute shaders that write to a storage texture. The window's surface would have to allow storage use, which `wgpu` reports per surface and the client does not check; otherwise an intermediate texture and a pass to draw it to the window are needed. NIS also needs its coefficient tables as textures. Neither was measured.

## Time per frame

An ignored test, `crates/renderer-wgpu/tests/scaling_cost.rs`, draws one frame of the owner's recording (frame 600 of the T128 recording, 1920×1080) with each filter, 200 times after 20 to warm up, into a texture of the output's size, and reads the GPU's time from the start of the first pass to the end of the last with timestamp queries. The 1280×720 source is the same frame made smaller by FFmpeg's Lanczos, standing in for the "Reduced" stream. It also writes each result as an image under `target/probe/t139/`, which is never committed: the frame shows the owner's account.

The mean, in milliseconds, with the largest of the 200 in brackets, on the Windows target machine, built for release on 2026-12-11:

**NVIDIA RTX PRO 500 Blackwell Laptop GPU** (Vulkan; the GPU the client uses for video):

| Case | Bilinear | Catmull-Rom (full) | Catmull-Rom (9 taps) | Lanczos-3 | EASU | EASU + RCAS |
|---|---|---|---|---|---|---|
| 1280×720 to 2560×1440 | 0.06 (0.07) | 1.15 (1.27) | 0.42 (0.42) | 3.37 (3.78) | 0.34 (0.36) | 0.48 (0.50) |
| 1920×1080 to 2560×1440 | 0.05 (0.07) | 1.13 (1.13) | 0.42 (0.43) | 3.44 (3.70) | 0.33 (0.34) | 0.47 (0.48) |
| 1920×1080 to 3840×2160 | 0.12 (0.14) | 2.65 (2.74) | 0.97 (1.11) | 7.71 (8.64) | 0.76 (0.78) | 1.08 (1.09) |
| 1920×1080 to 1280×720 | 0.01 (0.02) | 0.44 (0.45) | — | 1.46 (1.51) | — | — |
| 1920×1080 to 960×540 | 0.01 (0.01) | 0.36 (0.39) | — | 1.08 (1.13) | — | — |

**Intel Arc Pro 140T** (Vulkan; the laptop's integrated GPU, which the client does not use for video):

| Case | Bilinear | Catmull-Rom (full) | Catmull-Rom (9 taps) | Lanczos-3 | EASU | EASU + RCAS |
|---|---|---|---|---|---|---|
| 1280×720 to 2560×1440 | 0.30 (2.65) | 1.91 (3.50) | 0.64 (1.84) | 7.48 (9.32) | 0.71 (1.46) | 1.06 (2.08) |
| 1920×1080 to 2560×1440 | 0.23 (1.04) | 1.97 (3.51) | 0.67 (1.52) | 7.33 (9.82) | 0.72 (1.50) | 1.04 (2.08) |
| 1920×1080 to 3840×2160 | 0.45 (1.14) | 4.31 (7.90) | 1.31 (2.40) | 16.39 (20.56) | 1.48 (2.59) | 2.47 (4.03) |
| 1920×1080 to 1280×720 | 0.08 (0.99) | 0.74 (1.71) | — | 3.39 (5.00) | — | — |
| 1920×1080 to 960×540 | 0.06 (0.08) | 0.60 (1.23) | — | 2.51 (3.60) | — | — |

A dash: the filter does not make pictures smaller. The Intel GPU also drives the laptop's screen, which explains its larger maxima.

What the figures show:

- EASU costs about a third of a millisecond on the NVIDIA GPU at 1440p, less than the 9-tap Catmull-Rom; RCAS adds about 0.15 ms.
- Lanczos-3 in one 2D pass is the dearest: up to 7.7 ms at 4K on the NVIDIA GPU and 16.4 ms on the Intel GPU, which is a whole frame at 60 frames per second. Run one axis at a time it would read 12 texels per plane in place of 36, but needs an intermediate texture.
- For making smaller, the full Catmull-Rom with its widened kernel costs about 0.4 ms on the NVIDIA GPU.

## Quality

The images under `target/probe/t139/` show the same frame scaled by each filter, for the owner to compare by eye. Viewed at three times their size, the agent could see that bilinear is the softest when making larger, but could not rank the others reliably at the size shown; the owner's view decides.

## The owner's choice

On 2026-12-11 the owner chose four filters for T140 to offer: **bilinear**, **Catmull-Rom**, **FSR 1** and **Lanczos-3**, after the agent suggested the first three and left Lanczos-3 out for its cost. FSR 1 makes pictures larger only, so the agent suggested that it hands over to Catmull-Rom when the window is smaller than the stream. Left to T140's spec: whether FSR 1 runs RCAS after EASU, and whether Lanczos-3 runs one axis at a time to lower its cost.

## NIS (2026-12-14, #199)

On 2026-12-14 the owner asked for NVIDIA Image Scaling (NIS) as a filter, after weighing the temporal upscalers (FSR 2 and later, DLSS, XeSS) and OptiScaler. Those were not taken: they need motion vectors, depth and camera jitter from a game's renderer, which a video stream does not carry, and OptiScaler is a proxy DLL that intercepts a game's own upscaler calls.

### The owner's choices

- NIS is ported as a fragment shader, in one pass into the target like EASU, not as NVIDIA's compute shader with an intermediate texture.
- Two entries: "NIS" at NVIDIA's sharpness 0 and "NIS (sharpened)" at 0.5; `nis` and `nis-sharpened` in the file and on the command line.

### The port

`fs_nis` in `scaling.wgsl` and `nis.rs` follow NVScaler (`NIS_Scaler.h`, with NV12 input) and `NVScalerUpdateConfig` and the coefficient tables (`NIS_Config.h`) of NVIDIA Image Scaling v1.0.3, commit `35e13ba3`. Where it differs from NVIDIA's code:

- Each pixel reads its own 6x6 luma support with 9 gathers and works out its four edge map entries, where the compute shader shares both across a tile.
- The luma is expanded from limited range to levels in 0..1 and clamped there, since NIS's thresholds and sharpening ramp are for display-referred values in that range.
- The result goes to RGB through the renderer's BT.709 conversion, with NIS's luma in place of the bilinear luma. NVIDIA's NV12 mode uses BT.601 coefficients.
- As with EASU, NIS runs at any enlargement, though NVIDIA's config accepts 1x to 2x on each axis only; a picture drawn smaller takes Catmull-Rom.
- The arrays are indexed by constants. A first port that indexed them in loops at run time took 2.25 ms at 1920x1080 to 2560x1440 and 5.28 ms to 3840x2160 on the NVIDIA GPU, four to five times the final port, and about the same as the final port on the Intel GPU. Removing parts of the shader one at a time put the cost in the 6x6 base filter's loops. The final port's images differ from the first port's in at most 25 bytes each, by one level.

### Time per frame

The same test and frame as above, built for release on 2026-12-14 on the same Windows machine, with the other filters run again for comparison. The mean in milliseconds, with the largest of the 200 in brackets:

| Case | GPU | EASU | EASU + RCAS | NIS | NIS (sharpened) |
|---|---|---|---|---|---|
| 1280×720 to 2560×1440 | NVIDIA | 0.34 (0.38) | 0.50 (0.52) | 0.47 (0.49) | 0.47 (0.49) |
| 1920×1080 to 2560×1440 | NVIDIA | 0.35 (0.38) | 0.54 (0.58) | 0.51 (0.52) | 0.50 (0.51) |
| 1920×1080 to 3840×2160 | NVIDIA | 0.80 (0.83) | 1.12 (1.13) | 1.02 (1.04) | 1.07 (1.11) |
| 1280×720 to 2560×1440 | Intel | 0.76 (2.91) | 1.18 (4.13) | 0.92 (3.63) | 0.87 (2.95) |
| 1920×1080 to 2560×1440 | Intel | 0.82 (4.22) | 1.17 (5.52) | 0.89 (3.99) | 0.92 (3.46) |
| 1920×1080 to 3840×2160 | Intel | 1.63 (5.91) | 2.53 (6.84) | 1.82 (4.79) | 1.83 (6.43) |

NIS costs a little more than EASU and a little less than EASU with RCAS on both GPUs. Its sharpness does not change its cost. The images are under `target/probe/t139/` for the owner to compare by eye, beside the other filters'.

On 2026-12-14 the owner tried both NIS entries in a live session on Windows with the NVIDIA GPU, and reported that they appear to work fine.

## Not verified

- The Linux target machine's AMD GPU: the same test runs there with `SERIOUSX_NV12_DIR` pointing at the two NV12 frames.
- The time inside a live session, where the renderer also draws the window's controls and the decoder shares the GPU.
- How EASU, RCAS and NIS treat the compression artefacts of the stream: AMD asks for input without "high amplitude noise", and NVIDIA notes that sharpening "can enhance noisy or grainy regions".
- NIS's quality beyond 2x on each axis, outside NVIDIA's config's range.
- The hardware video processors, which were not measured.
