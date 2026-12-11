# T128: Decision record for the software H.264 decoder

## Spec

[spec-TASK-128](../specs/spec-TASK-128.md)

## Work carried out

1. **Research.** crates.io data and READMEs for OpenH264, `ffmpeg-next` and two pure Rust decoders; OSV queries for `libloading`; FFmpeg's `frame.h` at n4.4, n5.1, n6.1, n7.1, n8.0 and n9.1. Archived in `research/sources/t128-software-decoder-2026-12-11/` and indexed.
2. **Record.** `docs/decisions/m9-ffmpeg-decoder.md`: the owner's choice, the libraries and versions looked for and where, the functions used, the seven `AVFrame` fields read and why they hold across versions, the unsafe code, and the speed. A learning, `.learnings/ffmpeg-frame-head-is-stable.md`, keeps the rule on the frame's fields.
3. **Measurement.** T129's ignored test decoded the owner's 30 second recording, built for release: 3.5 ms per 1920 by 1080 picture in WSL with FFmpeg 6.1, and 4.3 ms on Windows with FFmpeg 9.1, both on the Windows target machine.

## Deviations from the spec

- The speed was not measured on the Linux target machine itself, only in WSL on the Windows target machine. The owner chose on 2026-12-11 to close the task on these two measurements.
- The first Windows attempt found a 32-bit FFmpeg that the client could not load and reported as not found; that became bug B20, fixed, and the record describes the refusal of a build for another processor.

## Verification

- Both measurements, as above. The record's statements about the loader and the fields are covered by T129's and B20's tests and by the archived headers.

## Result reported to the owner

FFmpeg decodes the console's 1080p stream in 3.5 ms (WSL) and 4.3 ms (Windows) per picture, well inside a frame at 60 frames per second.

## Not verified

- The speed on the Linux target machine, at 2560 by 1440, and with FFmpeg releases other than 6.1 and 9.1.
- A live stream with `--decoder ffmpeg`.

## Follow-up

None.
