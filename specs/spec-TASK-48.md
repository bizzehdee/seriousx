# T48: Frame types in `core`

## Source

- Phase document: [Phase 5](../tasks/task_phase_5.md).
- [Architecture](../docs/architecture.md#core-interfaces): `FrameData`, `VideoFrame`, and rules 2 to 4 of the core interfaces.
- The owner's decision of 2026-12-10: `core` names `wgpu` types directly.

## Scope

In scope:

- `Nv12Planes`: a picture in NV12 form in system memory. It cannot be built with planes whose lengths do not fit the picture size.
- `GpuTexture`: a picture in NV12 form in GPU memory, as `wgpu` views of its two planes.
- `FrameData`: one of the two.
- `VideoFrame`: the data and both timestamps.
- `wgpu` 30.0.2 as a dependency of `core`, with the pin in the workspace manifest.
- The owner's decisions in the desk-check record, and the sentence on `wgpu` in dependency rule 1 of the architecture.

Out of scope:

- Colour space and range of a frame. The recorded stream names none. The renderer task decides what it needs.
- The error types (T49) and the traits (T50).

## Design

The architecture's outline gives `VideoFrame` a `size` field. The planes and the texture know their size already, so `VideoFrame::size` is a method that reads it from the data. One picture then has one size.

## Done when

- The types exist in `core`, one in each file, and `core` exports them.
- Tests show: planes of the right lengths are accepted for an even and an odd picture size; a wrong luma length, a wrong chroma length and an empty picture are refused with the reason; a frame reports the size of its data, for a picture in system memory and for one in GPU memory.
- The checks pass on Windows and on Linux.

## Checks

`cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --workspace --all-targets --locked`, `cargo test --workspace --locked`, on Windows and in WSL. The test with a picture in GPU memory uses the `noop` backend of `wgpu`, which needs no GPU.
