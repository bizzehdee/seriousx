# T129: FFmpeg decoder backend

## Spec

[spec-TASK-129](../specs/spec-TASK-129.md)

## Work carried out

1. **Crate.** `crates/decoder-ffmpeg` (`seriousx-decoder-ffmpeg`): `library.rs` finds and loads `avcodec` and `avutil` of FFmpeg 4.4 to 9.1 and looks up their functions; `decoder.rs` decodes with FFmpeg's `h264` decoder (`+low_delay`, slice threads); `convert.rs` turns `yuv420p`, `yuvj420p` and `nv12` pictures into NV12; `backend.rs` gives `FfmpegBackend`, named `ffmpeg`. Unit tests cover the file names, the version pairs, each conversion with padded rows, and the error mapping. Two ignored tests open the installed FFmpeg's decoder and decode the recording that `SERIOUSX_H264_SAMPLE` names.
2. **Wiring.** `pipeline` has the feature `ffmpeg`, on by default, and the candidate after `gpu-video`; `decoder_names` lists it only when FFmpeg loads, so the settings window does the same. The workspace pins `libloading = "=0.8.9"`. `docs/architecture.md`, `docs/stack.md` and `docs/features.md` name the crate and the decoder.
3. **Measurement.** The ignored test decoded the owner's 30 second recording in WSL with FFmpeg 6.1, built for release: 1058 pictures of 1920 by 1080 from 1059 frames, 3.5 ms each. The figure is in [T128's record](../docs/decisions/m9-ffmpeg-decoder.md).

## Deviations from the spec

- `pipeline`'s test `the_test_pattern_is_taken_only_when_named` assumed that no decoder works without a GPU. With FFmpeg installed, as in WSL, `ffmpeg` does, so the test now checks that the test pattern is never taken unless named, whatever else is taken.
- FFmpeg writes its own messages to standard error (for example, a reference to a missing parameter set at the start of the recording). The spec did not cover them, and the client does not route them into its log.

## Verification

- Windows, without FFmpeg: `bash target/win-check.sh` passed (617 tests); `an_installed_ffmpeg_opens_its_h264_decoder` fails as expected with "no FFmpeg 4.4 to 9.1 was found".
- Linux (WSL, FFmpeg 6.1): the check script passed (645 tests); both ignored tests passed, the second on the owner's recording.

## Result reported to the owner

The FFmpeg decoder works with WSL's FFmpeg 6.1 at 3.5 ms per 1080p picture; on Windows it is offered once FFmpeg's `bin` folder is on `PATH`.

## Not verified

- A live stream with `--decoder ffmpeg`, with and without `--renderer software`.
- Loading and decoding on Windows, where FFmpeg is not installed.
- FFmpeg releases other than 6.1.

## Follow-up

- T128: the speed on Windows and on the Linux target machine.
