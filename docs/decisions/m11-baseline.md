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

**How to run it.** On each target machine, with the release build of the commit under test, at the default settings and with the window as it opens:

1. Run `seriousx --verbose play --measure --console <name>` so the session starts without the picker.
2. Show moving video on the console, the same each time (a game's attract screen or a video), for at least 5 minutes.
3. Close the window. The summary is written when the session ends.

The binary and package sizes are those of the release workflow's steps, `cargo build --release --locked -p seriousx-app` then the packaging scripts.

## Linux target machine

- Machine: AMD Ryzen 9 5950X, Ubuntu 26.04.1, kernel 7.0.0-48-generic.
- Commit: 7081cf5 (the release binary and packages; the run is to come).

| What | Bytes |
|---|---|
| Release binary `seriousx` | 30,192,592 |
| `seriousx-0.1.0-linux-x86_64.tar.gz` | 11,930,369 |
| `seriousx_0.1.0-1_amd64.deb` | 8,362,372 |
| `seriousx-0.1.0-1.x86_64.rpm` | 9,032,770 |

The Flatpak is built by Flathub from source, outside the release workflow, so its size is not measured here.

Run: to come.

## Windows target machine

Not measured yet.

## Result

To come, when both machines are measured.
