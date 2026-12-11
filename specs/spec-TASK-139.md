# T139: Decision record for the scaling filter

## Source

- Phase document: [Phase 10](../tasks/task_phase_10.md). The owner asked on 2026-12-11 for scaling "properly, rather than basic resizing", and whether a hardware way keeps the delay low.
- Feature: [Scaling filter](../docs/features.md#scaling-filter). T140 builds the option with the filters the owner chooses from this record.

## Scope

In scope:

- **Filters.** For each one: how it scales the picture up and down, whether it fits in the renderer's one pass (which reads the NV12 planes and writes the window), and its licence:
  - Measured: bilinear (today), Catmull-Rom bicubic, Lanczos with three lobes (its kernel widened when the picture is made smaller), FSR 1's EASU applied to the luma plane, and EASU followed by RCAS.
  - Described from their sources, not measured: NVIDIA Image Scaling, AMD CAS, mpv's elliptical (EWA) Lanczos, and the hardware video processors (Intel Video Super Resolution and NVIDIA RTX Video Super Resolution through Direct3D 11; VA-API's scaling on Linux).
- **Measurement.** An ignored test in `crates/renderer-wgpu` draws a frame of the owner's recording with each measured filter into a texture of the window's size and reads the GPU's time for the pass with timestamp queries. Its filter shaders live with the test, so that T140 can move the chosen ones into the renderer. It writes each result as a BMP image under `target/probe/`, never committed, for the owner to compare by eye.
  - Cases: 1280×720 to 2560×1440, 1920×1080 to 2560×1440, 1920×1080 to 3840×2160 (larger), and 1920×1080 to 1280×720 and to 960×540 (smaller).
  - Machines: the Windows target machine's NVIDIA GPU, which the client uses for video, and its Intel GPU, run by the agent. The Linux target machine's AMD GPU when the owner runs the same test there.
- **Porting.** The shaders of EASU and RCAS are ported from AMD's `ffx_fsr1.h` (MIT) to WGSL, with an entry in `NOTICE`.
- The record `docs/decisions/m9-scaling-filter.md`, with the sources archived in `research/sources/t139-scaling-2026-12-11/` and indexed.

Out of scope:

- The option itself, the settings window and the file: T140.
- Temporal upscalers (FSR 2 and later, DLSS, XeSS): they need motion vectors and depth from a game's renderer, which a video stream does not have.

## Done when

- The record gives each filter's fit with the renderer, its licence, its quality up and down as its sources describe it, and its measured time per frame for each case on the Windows target machine, with what stays unverified.
- The images exist for the owner to compare, and the owner has chosen the filters T140 offers.
