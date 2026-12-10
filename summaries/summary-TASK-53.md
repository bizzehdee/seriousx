# T53 summary: `renderer-wgpu` presents a frame in system memory

Spec: [spec-TASK-53](../specs/spec-TASK-53.md). Finished on 2026-12-10. Commit `d2dce66`.

## What was done

- `core`: `GraphicsContext` gains `surface`, absent without a window. `PresentMode` with `NoTearing` (the default), `Vsync`, `Mailbox` and `Immediate`.
- `renderer-wgpu`:
  - `Nv12Painter` (`nv12_painter.rs`, `nv12.wgsl`): uploads the two planes, keeps the textures while the picture size stays, and draws BT.709 limited-range RGB into the fitted part of the target, the rest black.
  - `fit` (`fit.rs`): the largest centred rectangle with the picture's shape.
  - `present_mode_choice`: Mailbox, Immediate or Fifo from what the driver offers, with Fifo as the fallback and a warning.
  - `WgpuRenderer` (`renderer.rs`): picks an 8-bit surface format, draws into a view without sRGB encoding, reconfigures an outdated or lost surface and drops that frame, and refuses a frame in GPU memory.
  - `WgpuRendererBackend` (`backend.rs`): the name `wgpu`.

## Checks

Run on 2026-12-10, each with exit code 0: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --workspace --all-targets --locked`, `cargo test --workspace --locked`.

| Machine | Tests passed | Failed |
|---|---|---|
| Windows | 280 | 0 |
| Linux (WSL) | 297 | 0 |

`cargo test -p seriousx-renderer-wgpu --lib -- --ignored` passed on Windows: white, red, blue and black come out within 3 of the expected RGB values, and the bar beside a narrower picture is black. Twelve tests are new, one of them ignored by default.

## Deviations from the spec

- One test more than the spec names: a target of another format is reported by validation. It shows that the validation tests on the `noop` backend can fail.

## Not verified

- Which adapter `wgpu`'s default request chose for the colour test. T54's log on the same machine shows the NVIDIA GPU for the context of `play`.
- A surface that is outdated, lost or occluded. No test makes one.
- Validation errors outside a test reach `wgpu`'s default handler, which panics. The owner of the device is `pipeline`; recovery is T61.
