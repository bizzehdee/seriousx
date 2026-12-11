# Only the head of FFmpeg's `AVFrame` is the same in every release

Established: 2026-12-11, from FFmpeg's `libavutil/frame.h` at n4.4, n5.1, n6.1, n7.1, n8.0 and n9.1 (archived in `research/sources/t128-software-decoder-2026-12-11/ffmpeg-headers/`), for T128.

The client loads FFmpeg at run time, so one build must work with any FFmpeg from 4.4 to 9.1. Structure layouts differ between those releases, so the client must not read or write a field past the ones below.

- **Safe to read:** the first seven fields of `AVFrame`: `data[8]`, `linesize[8]`, `extended_data`, `width`, `height`, `nb_samples`, `format`. They are identical, in this order, in all six headers.
- **Do not write fields.** Fill a packet with `av_packet_from_data`, set options by name with `av_opt_set`, and read a pixel format by name with `av_get_pix_fmt_name`; pixel format numbers changed between releases.
- **Check the version.** `avcodec_version() >> 16` must be the major of the file loaded.

Read when changing `crates/decoder-ffmpeg`, widening the FFmpeg versions it accepts, or reading another FFmpeg structure. Detail: [the record](../docs/decisions/m9-ffmpeg-decoder.md).
