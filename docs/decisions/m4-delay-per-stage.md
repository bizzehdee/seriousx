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

Not recorded. The owner saw the overlay on Windows in M4 (T62), but its figures were not written down. M8 records them.
