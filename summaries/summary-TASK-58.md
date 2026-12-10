# T58 summary: `renderer-wgpu` presents a frame in GPU memory

Spec: [spec-TASK-58](../specs/spec-TASK-58.md). Finished on 2026-12-10. Commit `13a7d67`.

## What was done

- `GpuTexture` gains `device`. `decoder-gpu-video` fills it with the shared device.
- `Nv12Painter::draw_gpu_picture` draws from the two plane views with a bind group made for the frame; `draw` and it share one pass.
- `WgpuRenderer`: `accepts_gpu_frames` is true; `present` takes a GPU frame from its own device and refuses one from another device (`check_device`).
- Learning: [`wgpu` tells devices apart only within one instance](../.learnings/wgpu-device-equality-ignores-instance.md).

## Checks

Run on 2026-12-10, each with exit code 0: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --workspace --all-targets --locked`, `cargo test --workspace --locked`.

| Machine | Tests passed | Failed |
|---|---|---|
| Windows | 303 | 0 |
| Linux (WSL) | 320 | 0 |

`cargo test -p seriousx-renderer-wgpu --lib -- --ignored` passed on Windows: white, red, blue and black come out right through plane views as through system memory. Four tests are new.

The test that refuses a frame from another device first failed: two `noop` devices from two instances compared equal. Candidates: `wgpu` compares devices by an index that each instance counts alone, or the test helper shared one device. `wgpu`'s source confirmed the first (`impl_eq_ord_hash_proxy!(CoreDevice => .id)`). The test now makes its second device from the same instance, as the client would.

## Deviations from the spec

None.

## Not verified

- A decoded console picture on screen. That needs the live path (T59).
- A picture of `gpu-video` drawn through its own plane views on the GPU: the colour test uses plane textures that the test makes.
