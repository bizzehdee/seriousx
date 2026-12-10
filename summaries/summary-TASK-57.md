# T57 summary: `decoder-gpu-video`

Spec: [spec-TASK-57](../specs/spec-TASK-57.md). Finished on 2026-12-10. Commit `bded92d`.

## What was done

- `GpuVideoDecoder` (`crates/decoder-gpu-video/src/decoder.rs`): `gpu-video`'s decoder with the `Streaming` usage hint. Each submit decodes the frame, sends `SignalFrameEnd`, and takes the newest picture from the callback's channel as `FrameData::Gpu` with a view of each plane. A frame marked as not contiguous is preceded by `SignalDataLoss`. The first frame that gives no picture is logged as a warning.
- `decode_error` (`decode_error.rs`): `InvalidInputData`, parser errors, `CorruptedState` and `IncorrectData` ask for a keyframe; every other error is `Failed`.
- `GpuVideoBackend` (`backend.rs`), named `gpu-video`: refuses a device that `request_video_device` did not create.
- `pipeline`: the backend is the first decoder candidate.
- `tests/recorded_stream.rs`: an ignored test that decodes the file named by `SERIOUSX_H264_SAMPLE`, frame by frame, and waits for the next keyframe after a keyframe request.

## Checks

Run on 2026-12-10, each with exit code 0: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --workspace --all-targets --locked`, `cargo test --workspace --locked`.

| Machine | Tests passed | Failed |
|---|---|---|
| Windows | 299 | 0 |
| Linux (WSL) | 316 | 0 |

The ignored test on Windows, NVIDIA GPU, with the owner's two recordings:

| Recording | Frames decoded | Keyframe requests | CPU time per frame |
|---|---|---|---|
| Run 1, 10 s | 578 of 578 | 0 | 1.36 ms |
| Run 2, 45 s | 2,422 of 2,676 | 1 | 1.40 ms |

Every decoded frame gave its picture before the next frame was submitted: no frame was held.

Run 2 failed at frame 2,422 with "Decoder is in a corrupted state. Waiting for IDR frame". Candidates: a frame missing from the file, a fault with picture-order-count type 2 (only run 2 uses it), a wrong cut by the test's splitter, and the Blackwell fault. A script read `frame_num` from each slice header of the file: `frame_num` 42 is missing before frame 2,422, and the stream does not allow gaps. That confirms the first candidate. The other three are ruled out: 2,422 frames of type 2 decoded before it, the gap is in the file and not in the cut, and the error comes from `gpu-video`'s reference bookkeeping on the CPU, not from the GPU. The file has no keyframe after the gap, so the remaining 254 frames are skipped.

## Deviations from the spec

- The spec said the recorded-stream test fails on any error. A recording can miss a frame that the network lost, so the test now accepts a keyframe request and skips to the next keyframe, as recovery will. Any other error still fails it.

## Not verified

- The time the GPU needs for each frame. The figure above is the time of the calls on the CPU, with up to three submissions in flight.
- Linux: WSL has no Vulkan Video, so the decoder ran there only in the tests without a GPU.
- A picture on screen: the renderer refuses frames in GPU memory until T58.
