# M9: The FFmpeg decoder

Researched on 2026-12-11 by the code agent, for T128 in [Phase 10](https://github.com/bizzehdee/seriousx/milestone/10). The owner chose FFmpeg the same day, and chose that it is never required to build the client nor shipped with it: the client loads an installed FFmpeg at run time and offers the decoder only where one is found.

## The choice

The candidates were Cisco's OpenH264 through the `openh264` crate, FFmpeg through `ffmpeg-next`, and the pure Rust decoders `rust_h264` and `rusty_h264-decoder` (crates.io data and READMEs in `research/sources/t128-software-decoder-2026-12-11/`). The owner chose FFmpeg, because the same library can later give hardware decoding (VA-API on Linux, D3D11VA on Windows) as a fallback for `gpu-video`.

`ffmpeg-next` links FFmpeg when the client is built, so every build would need FFmpeg's development files and every package would need FFmpeg. The owner did not want that. The client therefore loads FFmpeg's shared libraries itself, through `libloading` 0.8.9, which the owner approved; it was already in the lock file through `ash`. OSV lists no advisory for `libloading` 0.8.9 or 0.9.1 (`osv-libloading-*.json`).

## The libraries looked for

The client needs `avcodec` and `avutil` of one FFmpeg release. It tries these pairs, newest first, and takes the first that loads:

| FFmpeg | `avcodec` | `avutil` |
|---|---|---|
| 9.x | 63 | 61 |
| 8.x | 62 | 60 |
| 7.x | 61 | 59 |
| 6.x | 60 | 58 |
| 5.x | 59 | 57 |
| 4.4 | 58 | 56 |

The file names are `avcodec-<major>.dll` and `avutil-<major>.dll` on Windows, and `libavcodec.so.<major>` and `libavutil.so.<major>` on Linux. After loading, the client checks that `avcodec_version() >> 16` is the major it asked for; a library that gives another is not used.

## Where they are looked for

- **Windows.** Each folder of `PATH` that is an absolute path, in order. Before loading, the client reads the machine field of each library's header; a library built for another processor, such as a 32-bit FFmpeg for the 64-bit client, is refused with what to install in its place (bug B20). The client loads the libraries by their full path in that folder, with `LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32`, so that FFmpeg's own dependencies come only from its folder and from System32. A relative folder of `PATH` is skipped, and a bare file name is never loaded, so that no DLL is taken from the current folder, a known way to plant a library. When a folder holds both files and they cannot be used, the next folder is tried; if none can, the reason of the first is logged as a warning, without its path.
- **Linux.** The sonames above, through the system's library search (`dlopen`).

## The functions used

From `avcodec`: `avcodec_version`, `avcodec_find_decoder_by_name`, `avcodec_alloc_context3`, `avcodec_open2`, `avcodec_send_packet`, `avcodec_receive_frame`, `avcodec_free_context`, `av_packet_alloc`, `av_packet_free`, `av_packet_from_data` and `av_packet_unref`.

From `avutil`: `av_frame_alloc`, `av_frame_free`, `av_frame_unref`, `av_malloc`, `av_free`, `av_get_pix_fmt_name` and `av_opt_set`.

Each has the same declaration in FFmpeg 4.4 to 9.1. A missing function means that FFmpeg is not used.

## What is kept away from version changes

The size and layout of FFmpeg's structures change between releases. The client reads only the first seven fields of `AVFrame`: `data[8]`, `linesize[8]`, `extended_data`, `width`, `height`, `nb_samples` and `format`. They are the same, in the same order, in the `frame.h` of n4.4, n5.1, n6.1, n7.1, n8.0 and n9.1 (`libavutil/frame.h` in FFmpeg's repository at those tags). It writes no field of any structure:

- A packet is filled by `av_packet_from_data`, from a buffer of `av_malloc` with FFmpeg's 64 bytes of padding.
- The decoder's options are set by name with `av_opt_set`: `flags` `+low_delay`, `thread_type` `slice` and `threads` `0`, so that the decoder never holds a frame back for another.
- The pixel format is read by name with `av_get_pix_fmt_name`, because its numbers changed between releases. `yuv420p` and `yuvj420p` are converted to NV12 by interleaving the chroma planes; `nv12` is copied. Any other format asks for a keyframe.

`AVERROR(EAGAIN)` (-11 on both systems) and `AVERROR_EOF` are the only codes the client tells apart.

## The unsafe code

All of it is in the backend crate `crates/decoder-ffmpeg`, which denies `unsafe_op_in_unsafe_fn`. `library.rs` loads the libraries and looks up the functions; `decoder.rs` calls them and reads the frame's first seven fields through a `repr(C)` copy of them. Each block says why it is sound. The libraries are kept with the function pointers for the life of the process, so that no pointer outlives its library.

## Speed on a recording of the owner's console

The ignored test `each_frame_of_a_recording_is_decoded_in_time` decoded a 30 second recording of the owner's console (`record`, 2026-12-11), built for release:

| Machine | FFmpeg | Frames | Pictures | Size | Time per picture |
|---|---|---|---|---|---|
| Linux (WSL on the Windows target machine, Intel Core Ultra 7 255H, 16 threads) | 6.1 (Ubuntu's package; `avcodec` 60) | 1059 | 1058 | 1920 by 1080 | 3.5 ms |
| Windows (the Windows target machine, the same processor) | 9.1 (an LGPL shared win64 build; `avcodec` 63) | 1059 | 1058 | 1920 by 1080 | 4.3 ms |

The first frame of the recording referred to a picture parameter set it had not been given; FFmpeg reported it, the decoder asked for one keyframe, and every later frame decoded, on both systems. Both times are well inside the 16.7 ms of a frame at 60 frames per second.

## Not verified

- The speed at 2560 by 1440, the size of the live stream in the [stream resolution record](m9-stream-resolution.md); this recording was 1920 by 1080.
- The speed on the Linux target machine itself, and with FFmpeg releases other than 6.1 and 9.1.
- A live stream with `--decoder ffmpeg`, with and without `--renderer software`.
- FFmpeg writes its own messages, such as the one about the missing parameter set, to standard error; the client does not route them into its log.
