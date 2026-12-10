# T54 summary: `GraphicsContext` creation in `pipeline`

Spec: [spec-TASK-54](../specs/spec-TASK-54.md). Finished on 2026-12-10. Commit `4ad8bcb`.

## What was done

- `decoder-gpu-video`: `request_video_device` (`video_device.rs`) refuses an adapter without Vulkan Video, or without H.264 Main profile decode, and otherwise requests the device through `gpu-video`.
- `pipeline`: `create_graphics` and `GraphicsError` (`graphics.rs`), with the step through `gpu-video` behind the feature `gpu-video`, on by default. The adapter request sets `apply_limit_buckets` to false: no untrusted content sees the adapter.
- The `gpu-video` pin is in the workspace manifest.

## Checks

Run on 2026-12-10, each with exit code 0: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --workspace --all-targets --locked`, `cargo test --workspace --locked`.

| Machine | Tests passed | Failed |
|---|---|---|
| Windows | 281 | 0 |
| Linux (WSL) | 298 | 0 |

`cargo test -p seriousx-pipeline -- --ignored` passed on Windows. `cargo clippy -p seriousx-pipeline --all-targets --no-default-features -- -D warnings` passed. With `play --verbose` (T52) the log shows the Intel GPU passed over ("the adapter has no Vulkan Video support") and the NVIDIA GPU selected with video decode.

## Deviations from the spec

- The spec named a test of the log. The test checks instead that the chosen adapter decodes video; the spec was changed before the code. The log was read by hand in T52.

## Not verified

- On Linux only the build and the test without a GPU ran: WSL has no Vulkan Video. The target machine is T63.
- A machine where no adapter decodes video, which takes the plain `wgpu` path.
