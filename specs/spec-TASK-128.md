# T128: Decision record for the software H.264 decoder

## Source

- Phase document: [Phase 10](../tasks/task_phase_10.md). The owner's choices on 2026-12-11: FFmpeg, as the software decoder and later the hardware fallback; never required to build the client nor shipped with it, but loaded at run time from an installed FFmpeg and offered only when found; loaded through `libloading` 0.8.9, already in the build, approved by the owner.

## Scope

In scope:

- The libraries looked for (`avcodec` and `avutil`, FFmpeg 4.4 to 9.1: `avcodec` 58 to 63, `avutil` 56 to 61) and where: on Windows the absolute folders of `PATH`, loaded by full path with their dependencies looked for only in their own folder and in System32, so that no DLL is taken from the current folder; on Linux the system's library search.
- The functions used and the one structure read (the first seven fields of `AVFrame`), with the headers of 4.4, 5.1, 6.1, 7.1, 8.0 and 9.1 that show them the same; what is kept out of reach of version changes (packets through `av_packet_from_data`, options through `av_opt_set`, pixel formats by name).
- The unsafe code and where it lives.
- The decoder's speed on a recording of the owner's console: the time per frame, on Linux (WSL, FFmpeg 6.1) and on Windows when FFmpeg is installed there.
- The record `docs/decisions/m9-ffmpeg-decoder.md`, with the sources archived and indexed.

Out of scope:

- Hardware decoding through FFmpeg: a later task.

## Done when

- The record names the libraries, versions, functions, the loader's safety rules, the unsafe code, and the measured speed, with what stays unverified.
