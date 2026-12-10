# T48 summary: frame types in `core`

Spec: [spec-TASK-48](../specs/spec-TASK-48.md). Finished on 2026-12-10.

## What was done

- `Nv12Planes` and `Nv12SizeError` (`crates/core/src/nv12_planes.rs`): a picture in system memory. Planes whose lengths do not fit the size are refused with the reason.
- `GpuTexture` (`gpu_texture.rs`): the size and a `wgpu` view of each plane.
- `FrameData` (`frame_data.rs`) and `VideoFrame` (`video_frame.rs`).
- `wgpu` 30.0.2 is a dependency of `core`, pinned in the workspace manifest with the approved features. The tests of `core` add its `noop` feature.
- The owner's decisions of 2026-12-10 are in the [desk-check record](../docs/decisions/m4-decode-render-desk-check.md). [Architecture](../docs/architecture.md): rule 1 allows `wgpu` types in `core`, and the text on device creation follows `gpu-video` 0.5.0. [Stack](../docs/stack.md) names the approval.
- Learning: [`cargo` warns about a dependency that nothing uses](../.learnings/cargo-warns-about-unused-dependencies.md).

## Checks

Run on 2026-12-10, each with exit code 0: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --workspace --all-targets --locked`, `cargo test --workspace --locked`.

| Machine | Tests passed | Failed |
|---|---|---|
| Windows | 251 | 0 |
| Linux (WSL) | 268 | 0 |

Eight of them are new. The test with a picture in GPU memory runs on the `noop` backend of `wgpu` on both machines.

## Measured

`wgpu` in `core` added 59 entries to `Cargo.lock` and removed none. 46 are built on Windows and 35 on Linux.

## Deviations from the spec

- None in the code.
- Only the `wgpu` pin is in the workspace manifest. The other five approved pins were added and taken out again in the same task, because `cargo` warns about a workspace dependency that no crate uses. Each returns with the task that first uses it.

## Not verified

- That two plane views are all a renderer needs from a `gpu-video` frame. `GpuTexture` may change in T57 or T58.
