# T86: Adapter selection on Windows

## Spec

[spec-TASK-86](../specs/spec-TASK-86.md)

## Work carried out

1. **Check.** Read `create_graphics` and `video_device` in `crates/pipeline/src/graphics.rs`, written in T54. Each adapter that `wgpu` lists is tried in turn with `request_video_device`, and the first that gives a video device is taken. `wgpu`'s own adapter choice is used only when no adapter decodes video. Ran `seriousx play --decoder=test-pattern --verbose` under `timeout 8` on the Windows target machine. The log shows "passed over for video decode" for the Intel GPU, with the reason "the adapter has no Vulkan Video support", then "GPU selected" for the NVIDIA GPU with `video_decode=true`. No code changed, as the code already meets the task.

## Deviations from the spec

None.

## Verification

- The log above, on 2026-12-11.
- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --workspace --all-targets --locked` and `cargo test --workspace --locked` pass on Windows: 565 tests passed, none failed.

## Not verified

- A machine where no adapter decodes video, which takes `wgpu`'s own choice.
- The order in which the Intel GPU is listed twice (M0 record) does not show in the log: the log names it once, and the loop stops at the NVIDIA GPU.

## Follow-up

None.
