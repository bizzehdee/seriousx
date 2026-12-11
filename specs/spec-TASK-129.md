# T129: FFmpeg decoder backend

## Source

- Phase document: [Phase 10](../tasks/task_phase_10.md). [Spec of T128](spec-TASK-128.md) and its record.

## Behaviour

- A new crate `crates/decoder-ffmpeg` (`seriousx-decoder-ffmpeg`), a backend crate, so its unsafe code is allowed there and nowhere else; each unsafe block says why it is sound.
- **Loading.** `Ffmpeg::load` finds the newest pair of `avcodec` and `avutil` of FFmpeg 4.4 to 9.1, as T128 sets out, checks that `avcodec_version` gives the major of the file it loaded, and takes the functions it needs; any missing function means FFmpeg is not used. The result is kept for the process. `installed()` tells whether it loaded.
- **Decoding.** `FfmpegDecoder`: FFmpeg's `h264` decoder with the `low_delay` flag and slice threading only, so that it never holds a frame for another. Each encoded frame goes in as one packet; each picture out is converted to NV12 in system memory (`yuv420p` and `yuvj420p` by interleaving the chroma planes, `nv12` by copying), and only the newest waits. A picture in any other format, a failed send or receive, or a lost frame gives `DecodeError::KeyframeRequired`, so that recovery asks for a keyframe; a decoder that cannot be set up gives `Unsupported`.
- **Selection.** `FfmpegBackend`, named `ffmpeg`, in the decoder list after `gpu-video`, behind a feature of `pipeline` on by default. It is in `decoder_names`, and so in the settings window, only when FFmpeg loads. Choosing it, there or with `--decoder ffmpeg`, forces software decoding; with the `software` renderer it gives a live stream drawn in software.
- **Log.** Which FFmpeg was loaded (the versions, never a path that can hold the user's name), or why none was.

## Units of work

1. **Crate.** Loading, decoding and conversion, with tests: the library names per system and version; the NV12 conversion of each format, with padded rows; the error mapping; an ignored test that decodes a recording named by `SERIOUSX_H264_SAMPLE` and prints the time per frame.
2. **Wiring.** `pipeline` (candidate, names), the workspace manifest (`libloading = "=0.8.9"`), `docs/architecture.md` (the crate), `docs/stack.md`, `docs/features.md`.

## Done when

- The checks pass on Windows (without FFmpeg) and Linux (WSL, with FFmpeg 6.1).
- The ignored test decodes the owner's recording in WSL; its time per frame goes into T128's record.
- Unverified until the owner runs it: a live stream with `--decoder ffmpeg`, with and without `--renderer software`.
