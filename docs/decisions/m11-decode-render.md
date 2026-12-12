# M11: Decoding and rendering

T155 looked for time to gain in decoding and rendering, measured against [the baseline](m11-baseline.md) on the Linux target machine, as the owner decided on 2026-12-12. Three changes were kept, all on the FFmpeg path: a faster conversion of FFmpeg's pictures, FFmpeg decoding on a thread of its own, and a larger socket receive buffer, which [#194](https://github.com/bizzehdee/seriousx/issues/194) made a setting. The default path, `gpu-video`, leaves little to gain on the processor; each area is below with its figures, as a candidate or left with its reason.

## What is measured

`seriousx play --measure` gives, since T155 (`crates/app/src/performance.rs`, `crates/renderer-wgpu/src/frame_measure.rs`):

- **The present stage's steps**, in steps of 5 µs: running the UI, notifying the window, acquiring the surface's texture, uploading a picture in system memory ("none" when every picture is on the GPU), drawing and submitting, presenting.
- **The GPU finishing each frame**: from the return of the frame's present, and from its last packet, to the GPU's finishing its work. The thread `gpu done watch` asks `wgpu` every 250 µs while a frame is in flight, so each figure can be up to 0.25 ms late; for an empty submission on this machine it gives about 0.35 ms. It runs only with `--measure`.
- **GPU memory**: the memory that `wgpu`'s allocator has reserved on the renderer's device (`generate_allocator_report`), sampled every 5 s, the most seen. It is reserved blocks, not what is used in them, and does not see what `gpu-video` allocates outside `wgpu`.

Each percentile is the upper edge of its step.

## Linux target machine

Release builds on the machine of the baseline, 2026-12-12, each run a session with moving video at about 27 Mbit/s, 59.9 frames shown a second, `seriousx --verbose play --measure` with the options named. A run that shows "GPU drawing" near 1.9 ms used FSR1: the owner's configuration file had `scaling_filter = "fsr1"`, so the runs after it name `--scaling-filter bilinear`.

| Run | Commit | Decoder | Scaling | Length | Frames after a gap |
|---|---|---|---|---|---|
| A | e3a26e7 | `gpu-video` | FSR1 | 326.1 s | 0 |
| B | e3a26e7 | `gpu-video` | bilinear | 242.0 s | 1 |
| C | e3a26e7 | `ffmpeg` | bilinear | 248.8 s | 1 |
| D | dbeb198 | `ffmpeg` | bilinear | 190.8 s | 0 |
| E | c11819e | `ffmpeg` | FSR1 | 279.0 s | 1 |
| F | c11819e | `ffmpeg` | bilinear | 160.5 s | 0 |
| G | b791979 | `ffmpeg` | bilinear | 208.0 s | 0 |
| H | b791979 | `gpu-video` | Catmull-Rom | 75.2 s | 0 |
| I | b791979 | `gpu-video` | Lanczos-3 | 72.9 s | 0 |
| J | b791979 | `gpu-video` | FSR1, sharpened | 141.8 s | 0 |

D to G asked for a 1 MiB receive buffer (`--receive-buffer 1024` from E), which Linux reports as 2,097,152 bytes; A to C ran with the system's 212,992. The runs were shorter than the baseline's 5 minutes; their figures at the median and the 95th percentile agree with each other and with the baseline's where the build did not change them.

### The default decoder, `gpu-video`

| Run B, ms | Median | 95th | 99th | Maximum |
|---|---|---|---|---|
| Decode | 0.15 | 0.20 | 0.20 | 7.69 |
| Present | 0.25 | 0.25 | 0.30 | 0.79 |
| Total | 0.35 | 0.40 | 0.45 | 7.95 |
| GPU drawing | 0.07 | 0.08 | 0.12 | 0.14 |
| GPU finished after its present | 2.46 | 3.09 | 6.15 | 12.30 |
| GPU finished after its last packet | 2.76 | 3.41 | 6.51 | 12.62 |

| Run B, present steps, µs | Median | 95th | 99th | Maximum |
|---|---|---|---|---|
| Running the UI | 15 | 20 | 25 | 60 |
| Notifying the window | 5 | 5 | 5 | 31 |
| Acquiring the surface's texture | 40 | 45 | 50 | 99 |
| Uploading the picture | none | | | |
| Drawing and submitting | 105 | 120 | 140 | 651 |
| Presenting | 50 | 60 | 70 | 389 |

Processor 6% of one core, `seriousx draw` 4.6%; resident memory 106 MB at most; GPU memory 256 MB.

The decode and present stages, 0.35 ms at the median, are where the processor spends its time; the frame is not finished then. The GPU finishes 2.46 ms after the present at the median, where on the FFmpeg path, whose GPU only draws, it finishes 0.37 to 0.64 ms after (runs C, F, G). The difference, about 1.8 to 2.1 ms, is the GPU's decoding of the frame by `gpu-video`, which hands back the picture's textures as soon as the frame is submitted (`crates/decoder-gpu-video/src/decoder.rs`). That is inferred from the two paths' figures, not measured on its own. From the last packet to a finished frame takes 2.76 ms at the median.

Run A, with FSR1, drew in 1.92 ms of GPU time at the median, against 0.07 ms with bilinear, and finished 4.64 ms after the last packet. One acquire took 33.2 ms, the run's longest present, in one frame of 19,544.

### FFmpeg

| ms, median / 95th / 99th | C: before | F: conversion | G: decode thread |
|---|---|---|---|
| Decode | 8.15 / 13.10 / 14.70 | 6.75 / 10.55 / 12.45 | 7.10 / 9.70 / 19.10 |
| Present | 0.55 / 0.60 / 0.65 | 0.50 / 0.50 / 0.55 | 0.55 / 0.65 / 0.75 |
| GPU finished after its present | 0.64 / 0.69 / 0.70 | 0.37 / 0.66 / 0.69 | 0.36 / 0.66 / 0.67 |
| GPU finished after its last packet | 9.21 / 14.22 / 15.84 | 7.67 / 11.52 / 13.52 | 8.03 / 10.71 / 20.12 |
| Socket unread between two reads, µs | 80 / 12,680 / 14,520 | 2,020 / 9,990 / 12,230 | 10 / 70 / 80 |

| | C | F | G |
|---|---|---|---|
| Socket unread, share of the time | 53.3% | 43.6% | 0.3% |
| Longest unread stretch | 35.5 ms | 38.8 ms | 0.62 ms |
| `seriousx draw`, share of a core | 55.2% | 45.8% | 5.9% |
| `seriousx decode`, share of a core | | | 43.0% |
| Uploading the picture, median | 285 µs | 280 µs | 290 µs |
| Resident memory, most seen | 148 MB | 143 MB | 145 MB |

Run D, C's build with the 1 MiB buffer, gave a decode median of 8.75 ms against C's 8.15: two runs of nearly one build differ by about 0.6 ms at the median on this path. Run E, F's build with FSR1, gave a decode of 6.70 / 10.45 / 12.10 ms, in line with F; its GPU finished 2.18 ms after the present, from FSR1.

## The candidates

### The decoders' copies and waits

- **FFmpeg: a faster interleave of the chroma.** Kept, c11819e. Converting a `yuv420p` picture to NV12 took a median 1.87 ms at 1440p, nearly all of it the loop that interleaved Cb and Cr a byte at a time into a growing `Vec`. Writing the pairs into a buffer of the plane's full size lets the compiler vectorise the loop: the whole conversion takes a median 0.12 ms, with the same bytes, checked against the old loop at 1440p with padded rows. In the client the decode median fell from 8.15 to 6.75 ms and the 95th percentile from 13.10 to 10.55 (C to F), and the draw thread's share of a core from 55.2% to 45.8%.
- **FFmpeg: skipping a plane copy.** Dropped: copying the planes row by row, all that converting an `nv12` picture does, measured a median 0.09 ms at 1440p, too little to be seen among the runs' spread. The interleave above took its place, with the owner's approval.
- **FFmpeg: decoding on a thread of its own.** Kept, b791979, by the owner's decision on 2026-12-12. With the `ffmpeg` decoder, the recovering decoder runs on the thread `seriousx decode`; the draw thread hands it each frame and reads the socket meanwhile (`crates/app/src/decode_thread.rs`). From F to G:
  - The socket is unread 0.3% of the time, not 43.6%, and at most 0.62 ms, not 38.8 ms. Audio packets and the console's messages no longer wait behind a decode.
  - The 95th percentile improved by about 0.8 ms: decode 10.55 to 9.70, after the last packet 11.52 to 10.71.
  - The median worsened by 0.35 ms, decode 6.75 to 7.10 and after the last packet 7.67 to 8.03: a frame that arrives while the decoder is idle did not wait before either, so this is the cost of the hand-off. Its parts were not measured apart. Every present step on the draw thread also rose by 5 to 20 µs, as acquiring from 35 to 45 µs, which fits a draw thread that now sleeps between frames.
  - The 99th percentile rose from 12.45 to 19.10 ms for decode and from 13.52 to 20.12 ms after the last packet. A frame whose last packet arrives while the decoder is still busy with the one before now waits after it is read, where the measure counts the wait; before, it waited in the socket, before it was read, where no figure counts it, and F's socket figures show such waits up to 12.2 ms at the 99th percentile. So the rise is most likely the measure seeing a wait it did not see before. That reading is not proven: it would need the kernel's arrival time of each packet, which the client does not take.
- **`gpu-video`.** Left: it makes no copy of its own. Its decoding runs on the GPU, about 1.8 to 2.1 ms a frame by the inference above, in `gpu-video` and the driver.

### The upload of pictures in system memory

Left. On the FFmpeg path the renderer uploads each NV12 picture with `queue.write_texture` (`crates/renderer-wgpu/src/nv12_painter.rs`), which copies its 5.5 MB into `wgpu`'s staging memory: 280 to 290 µs at the median, about 20 GB/s. Saving the copy would need the decoder to convert into the renderer's mapped buffers, so that a decoder would depend on the renderer. The `gpu-video` path uploads nothing.

### The renderer's passes

Left: with bilinear scaling the GPU draws a frame in 0.07 ms at the median, and drawing and submitting takes 85 to 105 µs of the processor.

### The scaling filters

| Filter | Shader for a smaller picture | GPU drawing, median ms | Run |
|---|---|---|---|
| bilinear | bilinear | 0.07 | B |
| Catmull-Rom | full Catmull-Rom | 1.90 | H |
| FSR1 | full Catmull-Rom | 1.92 | A |
| FSR1, sharpened | full Catmull-Rom | 1.90 | J |
| Lanczos-3 | Lanczos-3 | 5.95 | I |

Runs H to J: `gpu-video`, at b791979, 75.2 s, 72.9 s and 141.8 s, none with a frame after a gap. Run H also asked for a 4 MiB receive buffer, which Linux gave as 8,388,608 bytes, #194's check.

In every run the window was smaller than the 2560 by 1440 picture. The figures show it: a picture drawn smaller takes the full Catmull-Rom with Catmull-Rom, FSR1 and FSR1 sharpened alike, while an enlarged one takes three different shaders, the 9-tap Catmull-Rom, EASU, and EASU then RCAS (`crates/renderer-wgpu/src/nv12_painter.rs`), and the three cost within 0.02 ms of each other. So FSR1's own passes were not measured on Linux, and the 1.92 ms of run A, which the owner took as FSR1's extra work, is Catmull-Rom's. The owner decided on 2026-12-12 to leave FSR1's cost while enlarging not measured on Linux; a 720p stream (`--max-resolution reduced`) in a window of at least 1280 by 720 would measure it.

Lanczos-3 takes 5.95 ms of GPU time a frame, a third of a frame at 60 a second, and its frame was finished 8.70 ms after its last packet at the median, against bilinear's 2.76 (B).

Measured by the client's own `--measure`, in a window, not by T139's `scaling_cost` test as the spec said, as the owner decided on 2026-12-12: the client gives each filter's cost at the stream's real size on this GPU without a recording. The default filter is not changed here: that is a change of a feature, out of the spec's scope.

### The present mode and frame latency

Left. The surface asks for a frame latency of 1, the least `wgpu` allows (`crates/renderer-wgpu/src/renderer.rs`), and the default present mode, "no tearing", takes Mailbox where the system offers it. Acquiring takes 35 to 45 µs at the median and presenting 45 to 50 µs. A change of the default present mode would be a change of a feature, out of the spec's scope.

### The GPU memory kept

- **Smaller memory blocks.** Dropped: it cannot be built. `wgpu`'s default memory hints, `Performance`, reserve blocks of 128 to 256 MB, which is the 256 MB every run shows. The device that draws is `gpu-video`'s whenever the adapter can decode video, as here, even with `--decoder ffmpeg`, and `gpu-video` 0.5.0 creates it with `MemoryHints::default()` written into its code (`backends/vulkan/vulkan_device/wgpu_api.rs`, lines 141 and 154); its `VideoDeviceDescriptor` takes features and limits only. The client's own device, which could take other hints, is used only where the adapter cannot decode video.

### The socket's receive buffer

Kept, dbeb198, by the owner's decision on 2026-12-12, and a setting since #194: `[network] receive_buffer_kib`, the settings window's "Receive Buffer" and `play --receive-buffer`, from 256 KiB to 16 MiB, 2 MiB by default. Run D, with 1 MiB asked, had no frame after a gap where C had one. Its decode median was 0.6 ms above C's, which this record takes as the spread between runs, as the buffer's size does not touch decoding. Since G the FFmpeg path reads the socket within 0.62 ms; on the default path the longest unread stretch was 7.9 ms (B), so the buffer holds at most a few packets on either.

## Result

Run K, the default path at the final build, b791979, by the baseline's method with `--scaling-filter bilinear`: 532.3 s, 31,899 frames received and shown, none after a gap.

| ms, median / 95th / 99th / maximum | Baseline, a4a6644 | K, b791979 |
|---|---|---|
| Decode | 0.15 / 0.20 / 0.20 / 7.39 | 0.15 / 0.20 / 0.25 / 7.01 |
| Present | 0.30 / 0.35 / 0.40 / 1.60 | 0.25 / 0.25 / 0.30 / 0.73 |
| Total | 0.40 / 0.45 / 0.55 / 7.70 | 0.35 / 0.40 / 0.50 / 7.26 |
| GPU drawing | 0.10 / 0.11 / 0.12 / 0.24 | 0.07 / 0.08 / 0.11 / 0.14 |
| GPU finished after its last packet | not measured | 2.82 / 3.74 / 5.89 / 13.72 |

Processor 7% of one core, `seriousx draw` 4.8% against the baseline's 4.9%, `gpu done watch` 0.5%; resident memory 105 MB at most, against 107; from the start to the first picture 6.58 s, against 13.84, a figure that follows the sign-in and the console's wake more than the client. Socket unread 2.2% of the time, at most 7.3 ms; receive buffer 4,194,304 bytes, Linux's report of the 2 MiB asked.

No figure of the baseline is worse beyond one step of its histogram: the decode's 99th percentile is 0.25 ms against 0.20, which T154's run gave too at a build that did not change decoding. The processor's extra 0.5% is `gpu done watch`, which runs only with `--measure`: `FrameMeasure`, which starts it and keeps the steps, is made only by `WgpuRenderer::measure` (`crates/renderer-wgpu/src/renderer.rs`), which `play` calls only with `--measure` (`crates/app/src/play.rs`). That was checked by reading the code, not by a run: the renderer cannot be built in a test without a window's surface. GPU drawing is lower from run B on, 0.07 ms against the 0.10 of the baseline and of T154's run, but T155 changed no pass and not where the GPU timer writes its timestamps, so it is not claimed as a gain; the window's size, which the runs did not note, is one candidate.

On the default path T155 kept no change that alters its figures: what it gained is on the FFmpeg path, where the last packet to a finished frame fell from 9.21 to 8.03 ms at the median and from 14.22 to 10.71 at the 95th percentile (C to G), and the socket is now read within 0.62 ms. Not measured, by the owner's decision: FSR1's cost while enlarging, on Linux. Windows is to come, with the baseline's run there.
