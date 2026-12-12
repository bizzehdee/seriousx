# M11: The baseline of the optimisation pass

Phase 12's rule is that every change is measured before and after on both target machines. This record is the "before" for T154 to T162 (T153): what the client measures, how to run it, and each machine's figures and package sizes. A later task measures the same way and compares with the figures here.

## What is measured

`seriousx play --measure`, a hidden option, gathers these figures over each session (`crates/app/src/performance.rs`):

- **Each stage's delay**, from the overlay's three instants of each frame shown: decode (the frame's last packet received to the decoder's picture), present (the picture to the renderer's return from presenting it) and total. Each is counted in steps of 0.05 ms up to 250 ms, with one count above. The median, the 95th and the 99th percentiles are by nearest rank, each given as the upper edge of its step, so no delay of that rank is longer. The maximum is exact. A rank above 250 ms gives the maximum.
- **Frames a second**: the frames shown, less one, over the time from the first to the last.
- **The GPU time of each frame's drawing**: from a timestamp before the renderer's first pass to one after its last, in the same encoder, by `wgpu`'s timestamp queries (`crates/renderer-wgpu/src/gpu_timer.rs`). Counted in steps of 0.01 ms up to 50 ms. It needs the adapter's `TIMESTAMP_QUERY` and `TIMESTAMP_QUERY_INSIDE_ENCODERS`, otherwise it is "not measured". A frame that finds its four read-back buffers in use is not timed. Drawing that the driver runs outside the encoder's timestamps, such as the compositor's, is not in it.
- **Each thread's processor use**: every 5 seconds from the first frame, each thread's user and system time from the system (`crates/process-figures`: `/proc/self/task` on Linux, a ToolHelp snapshot and `GetThreadTimes` on Windows). The time each name used, over the time passed, is its share of one core; threads of the same name are added together. A thread that ends between two samples is not counted for that stretch. The summary covers the whole 5-second stretches, not the start-up before the first frame and not the end after the last sample.
- **Resident memory**: at each sample, `VmRSS` on Linux and the working set on Windows. The most seen.
- **Start-up**: from the first line of `main` to the first picture shown, in the process's first session only.

It does not measure the network, the console or the display: the delay a player sees also holds the encode on the console, the network, and the display's scan-out after the present.

**Release builds only.** The owner saw on 2026-12-12 that a debug build's delays are about ten times a release build's, so a debug build's figures cannot be compared with these.

**How to run it.** On each target machine, with the release build of the commit under test, at the default settings and with the window as it opens:

1. Run `seriousx --verbose play --measure --console <name>` so the session starts without the picker.
2. Show moving video on the console, the same each time (a game's attract screen or a video), for at least 5 minutes.
3. Close the window. The summary is written when the session ends.

The binary and package sizes are those of the release workflow's steps, `cargo build --release --locked -p seriousx-app` then the packaging scripts.

## Linux target machine

- Machine: AMD Ryzen 9 5950X, Ubuntu 26.04.1, kernel 7.0.0-48-generic.
- Commit: 7081cf5, release build.

| What | Bytes |
|---|---|
| Release binary `seriousx` | 30,192,592 |
| `seriousx-0.1.0-linux-x86_64.tar.gz` | 11,930,369 |
| `seriousx_0.1.0-1_amd64.deb` | 8,362,372 |
| `seriousx-0.1.0-1.x86_64.rpm` | 9,032,770 |

The Flatpak is built by Flathub from source, outside the release workflow, so its size is not measured here.

Run on 2026-12-12: one session of 467.1 s with moving video, `seriousx --verbose play --measure` without `--console`, at the default settings. The stream was 2560x1440 at about 27 Mbit/s (the overlay's log lines). 27,992 frames were received, none after a gap, and 27,992 shown: 59.9 a second.

| Each frame, ms | Median | 95th | 99th | Maximum |
|---|---|---|---|---|
| Decode | 0.15 | 0.20 | 0.20 | 7.39 |
| Present | 0.30 | 0.35 | 0.40 | 1.60 |
| Total | 0.40 | 0.45 | 0.55 | 7.70 |
| GPU drawing | 0.10 | 0.11 | 0.12 | 0.24 |

- Processor, as a share of one core over 466 s: 6% in all. `seriousx draw` 4.9%, `stall watch` 0.5%, `seriousx` (the main thread) 0.2%, `cpal_alsa_out` 0.2%, `gpu-video: subm` 0.2%, `data-loop.0` 0.1%, `seriousx gamepa` 0.1%. Linux keeps 15 bytes of a thread's name, so the last is `seriousx gamepad`.
- Resident memory, the most seen: 107 MB. The 5-second samples rose from 102 MB in the first minute to 107 MB at the end; whether it keeps rising over a longer session is not known.
- From the client's start to its first picture: 13.84 s. Most of it is the streaming service's session start, which the client waits for. The run was started without `--console`; whether the console prompt asked, which would add the owner's answer to it, is not recorded.

Observed, for the tasks that follow, and not investigated here: the `stall watch` thread, which only watches for the client being stalled (B21), uses more of a core than the sound's thread. Decode's maximum, 7.39 ms, is one frame in about 28,000: its 99th percentile is 0.20 ms.

## Windows target machine

Not measured yet. The owner decided on 2026-12-12 to do the optimisation work on Linux first, each change measured on the Linux machine against the figures above, and to take the Windows run later.

## Result

On Linux, the baseline above. On Windows, to come.
