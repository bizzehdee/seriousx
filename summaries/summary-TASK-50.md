# T50 summary: backend traits and `GraphicsContext` in `core`

Spec: [spec-TASK-50](../specs/spec-TASK-50.md). Finished on 2026-12-10. Commit `974a6f9`.

## What was done

- `GraphicsContext` (`crates/core/src/graphics_context.rs`): the `wgpu` instance, adapter, device and queue.
- `VideoDecoder`, `Renderer`, `DecoderBackend` and `RendererBackend`, one in each file.
- `graphics_without_gpu`, behind the feature `test-support` of `core`: a context on the `noop` backend of `wgpu`. The test of T48 uses it now.

## Checks

Run on 2026-12-10, each with exit code 0: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --workspace --all-targets --locked`, `cargo test --workspace --locked`.

| Machine | State | Tests passed | Failed |
|---|---|---|---|
| Windows | This task's commit | 256 | 0 |
| Linux (WSL) | Commit `6873843`, which also holds T51 | 286 | 0 |

One test is new: a caller finds a decoder in a list of backends through the traits alone. `cargo check -p seriousx-core --features test-support` also passed on Windows. The Linux checks were not run on this task's commit alone.

## Deviations from the spec

None. The spec names the one change to the architecture's outline: `submit` takes an `EncodedVideoFrame`.

## Not verified

- `Renderer` and `RendererBackend` have no test. They hold no logic, and no renderer exists before T53.
- How a renderer gets the window's surface. `GraphicsContext` has none yet; T52 and T53 decide.
- Whether a decoder or renderer must be `Send`. The traits do not ask for it.
