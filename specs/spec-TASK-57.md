# T57: `decoder-gpu-video`

## Source

- Phase document: [Phase 5](../tasks/task_phase_5.md).
- [Features](../docs/features.md#video-stream). [Architecture](../docs/architecture.md#core-interfaces), rules 1, 3 and 5.
- [Desk check](../docs/decisions/m4-decode-render-desk-check.md#the-decoder) and its section on frame delay (A7).

## Scope

In scope:

- `GpuVideoDecoder`: decodes each submitted H.264 frame with `gpu-video` into a picture in GPU memory (`FrameData::Gpu`).
  - After each frame it sends `SignalFrameEnd`, so that the parser does not wait for the next frame.
  - Before a frame whose `contiguous` flag is false it sends `SignalDataLoss`.
  - It keeps the newest picture only; an older one that was not fetched is dropped and counted in the log.
  - When a frame gives no picture, it logs a warning once: the decoder held a frame (A7).
- `DecodeError` from `gpu-video`'s errors: a broken bitstream or lost references ask for a keyframe; a device fault or a stream that `gpu-video` cannot decode is `Failed`.
- `GpuVideoBackend`, named `gpu-video`. Its probe fails with a reason when the device was not created through `request_video_device`.
- In `pipeline`, the backend is the first decoder candidate, behind the feature `gpu-video`.

Out of scope:

- Showing the picture (T58). The live path (T59).

## Done when

- Tests without a GPU: the probe refuses a device of the `noop` backend with the reason; each kind of `gpu-video` error maps to the right `DecodeError`.
- A test on a GPU, ignored by default, that reads the H.264 file named by the environment variable `SERIOUSX_H264_SAMPLE`: every frame of the file gives one picture before the next frame is submitted, without an error, and all pictures have one size. It runs on Windows with both recordings of the owner's console, which stay outside the repository.
- The checks pass on Windows and on Linux.
