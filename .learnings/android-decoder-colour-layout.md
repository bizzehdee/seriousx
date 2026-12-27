# An Android decoder has its own order of the colours

Established: 2026-12-27, while building the MediaCodec decoder (#267).

- `COLOR_FormatYUV420Flexible` (0x7F420888) in the output format does not say how the picture lies in the buffer. The emulator's `c2.goldfish.h264.decoder` gives three planes (I420), so a reader that expects NV12 shows wrong colours.
- The output format's `image-data` buffer says it: Android's `MediaImage2`, 32-bit numbers with each plane's offset, step and row. `crates/decoder-mediacodec/src/layout.rs` reads it, and falls back to `stride` and `slice-height`.
- The first frames wait while the decoder starts: 50 ms for an input buffer was too short on a busy emulator.
