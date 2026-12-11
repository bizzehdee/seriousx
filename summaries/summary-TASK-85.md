# T85: Decision record for assumption A8

## Spec

[spec-TASK-85](../specs/spec-TASK-85.md)

## Work carried out

1. **Record.** Read the GPU drivers with `vulkaninfo --summary`: unchanged since the M0 record. Ran the ignored GPU tests of `pipeline` and `renderer-wgpu` on Windows; both passed. Ran `seriousx play --decoder=test-pattern --verbose` under `timeout 8`; the log shows the NVIDIA GPU selected with `video_decode=true`. Wrote `docs/decisions/a8-gpu-video-on-windows.md`, which also cites T57 and T59, and updated the A8 row of `docs/risks.md` with its revision row. No test added: the task records a check.

## Deviations from the spec

- The spec named one `cargo test` command for the three packages. Run as one command, it stopped at the recorded-stream test of `decoder-gpu-video`, which fails at once without `SERIOUSX_H264_SAMPLE` ("set SERIOUSX_H264_SAMPLE to a recorded H.264 file"), before the other two packages ran. The other two packages were then run in a second command. The recorded-stream test was not run, as the spec allowed when no recording is at hand.

## Verification

- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --workspace --all-targets --locked` and `cargo test --workspace --locked` pass on Windows: 565 tests passed, none failed.
- `cargo test -p seriousx-pipeline -p seriousx-renderer-wgpu --locked -- --ignored` passes on the NVIDIA GPU.

## Not verified

- Decoding a recording with the current build, and a live session: both need the console (T87).

## Follow-up

None.
