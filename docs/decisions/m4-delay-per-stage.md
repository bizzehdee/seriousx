# M4: Delay per stage

Working rule 11 in [Working rules](../working-rules.md) asks for the measured delay per stage at the end of M4, M8 and M9. This file records the figures, so that later milestones can compare against them.

## What the overlay measures

The overlay (`crates/pipeline/src/delay_meter.rs`) gives, once a second, the mean and the largest delay of the frames shown in that second:

| Row | From | To |
|---|---|---|
| decode | the frame's last packet received | the decoder's picture |
| present | the decoder's picture | the renderer's hand-over to the display |
| total | the frame's last packet received | the renderer's hand-over to the display |

It does not measure the console's encoding, the network, the time between a frame's first and last packet, or the time between the hand-over and the picture lighting up on the display. So the figures are the client's own share of the delay, not the delay a player feels.

## Linux target machine

Measured on 2026-12-10 in task T64, in one live session of `seriousx play` with moving video on the console. The owner read the overlay three times, at least 10 seconds apart.

- Machine: AMD Radeon RX 6750 XT on Mesa RADV 26.2.4, Ubuntu 26.04.1, Wayland session.
- Backends, from the log: decoder `gpu-video`, renderer `wgpu`; present mode `no-tearing`, which the renderer set up as Mailbox.
- Stream: the session's log does not give the picture size. A recording made on the same machine minutes earlier (T63) settled at 2560 by 1440.

| Reading | decode mean | present mean | total mean | decode max | present max | total max |
|---|---|---|---|---|---|---|
| 1 | 0.6 ms | 0.9 ms | 1.5 ms | 0.8 ms | 1.3 ms | 2.3 ms |
| 2 | 0.7 ms | 0.9 ms | 1.5 ms | 1.0 ms | 1.6 ms | 2.6 ms |
| 3 | 0.6 ms | 0.9 ms | 1.5 ms | 0.9 ms | 1.4 ms | 2.3 ms |

The owner did not read the overlay's frames-per-second line. From the log: 17,653 frames received, none after a gap, between the handshake and the end of the session, 294.9 seconds apart, so about 59.9 frames per second. That counts frames received, not frames shown.

The means and the maxima were read in two separate sets of three, so a row's means and maxima come from different seconds.

**Result.** The client adds about 1.5 ms on average, and at most 2.6 ms in the seconds read, between a frame's last packet and its hand-over to the display. That is under a tenth of one frame interval (16.7 ms at 60 frames per second). Whether this meets a limit is open question R4 in [Constraints](../constraints.md).

## Windows target machine

Measured on 2026-12-11 in task T95, in one live session with moving video on the console. The owner read the overlay three times, each reading's means and maxima together.

- Machine: the Windows target machine of the [M0 record](m0-vulkan-video-extensions.md#windows-target-machine), whose NVIDIA RTX PRO 500 Blackwell GPU (driver 597.34) the client selects for decoding ([A8 record](a8-gpu-video-on-windows.md)).
- Not known from this run: the session's log was not written, so the GPU, backends, present mode and build of this session are not confirmed by its own log, and the frames-per-second line was not read. The client's default on this machine is the `gpu-video` decoder, the `wgpu` renderer and the `no-tearing` present mode, set up as Mailbox (T85 to T87).

| Reading | decode mean | present mean | total mean | decode max | present max | total max |
|---|---|---|---|---|---|---|
| 1 | 1.2 ms | 1.5 ms | 2.7 ms | 2.0 ms | 2.6 ms | 4.6 ms |
| 2 | 1.3 ms | 1.6 ms | 2.9 ms | 2.5 ms | 2.5 ms | 5.0 ms |
| 3 | 1.3 ms | 1.9 ms | 3.0 ms | 3.0 ms | 3.0 ms | 5.1 ms |

In readings 1 and 2 the total mean is the sum of the decode and present means, as each frame's total is its decode plus its present. In reading 3 the sum is 3.2 ms against a total of 3.0 ms, more than rounding explains: its lines were most likely read across one of the overlay's refreshes, once a second.

**Result.** On Windows the client adds about 2.7 to 3.0 ms on average, and at most 5.1 ms in the seconds read, between a frame's last packet and its hand-over to the display: about twice the Linux figures (1.5 ms mean, 2.6 ms max), in both the decode and the present stage. That is under a third of one frame interval at 60 frames per second (16.7 ms). Why Windows takes longer is not investigated; the GPUs, drivers and systems all differ. Whether either meets a limit is open question R4 in [Constraints](../constraints.md).
