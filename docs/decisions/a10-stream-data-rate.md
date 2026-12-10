# A10: the data rate of the stream

Measured from the owner's run of `seriousx record --output screen.h264 --verbose` on 2026-12-10, on Windows, on the branch `feat/m3-transport` (commit `fbb72fb`), and from the file it wrote. The agent read the file on the owner's machine with a script that counts NAL units and reads the first sequence parameter set. The file is not in the repository. What the console screen showed during the run is not known to the agent.

Assumption A10 in [Risks](../risks.md): "A Remote Play stream needs about 1 to 3 MB per second. This is an estimate."

## What was measured

| Quantity | Value |
|---|---|
| Frames written | 578 |
| Bytes written | 31,882,613 |
| Time from the first frame to the last | 9.7 seconds |
| Data rate | 3.28 MB per second, which is 26.3 Mbit per second |
| Frame rate | about 60 frames per second (577 intervals in 9.7 seconds) |
| Average frame | about 55 kB |

A second run of 45 seconds on the same day wrote 131,573,787 bytes in 2676 pictures. At 60 pictures per second that is 44.6 seconds and about 2.95 MB per second. The time is computed from the picture count; the agent did not see the output of that run.

## What the file holds

| Property | Value |
|---|---|
| Size in pixels | 2560 by 1440 |
| Profile | Main (`profile_idc` 77), level 5.1 |
| Chroma format | 4:2:0 |
| Frames | Progressive, with 1 reference frame |
| NAL units | 578 slices, 4 sequence parameter sets and 4 picture parameter sets. No SEI and no access unit delimiter. |
| Pictures | 578, each in one slice. One frame of the transport is one picture. |
| Keyframes | 4: pictures 1, 2, 4 and 282. They hold 459 kB, 1.4% of the file. |

## Result

| Assumption | Result |
|---|---|
| A10 | **Measured: 3.28 MB per second in the first run and about 2.95 in the second**, at the top of the estimated range, for a stream of 2560 by 1440 at about 60 frames per second. As the assumption says, no design changes. |

## Consequences

- **The stream is 2560 by 1440, not 1920 by 1080.** The client's handshake names 1920 by 1080, as the reference does, and the console sent its own size. The decoder (phase 5) must take the size from the stream. A decoded frame at this size is about 5.5 MB in NV12, not the 3 MB of a 1080p frame.
- **The profile is Main.** The decoder must support it; the Vulkan check of M0 was made for H.264 decoding in general, not for this profile and level. This is to verify in phase 5.
- **The parameter sets come with each keyframe**, so a decoder can start at any keyframe of the stream.
- **The console sends keyframes early and on request.** Pictures 2 and 4 are keyframes that the client's timer did not ask for; their cause is not known.

## What this does not settle

- **Other content.** Two samples, of 9.7 and about 45 seconds, of unknown content. A fast game may need more, a still menu less.
- **Other consoles and settings.** The size in pixels may follow the console's display setting. This was not tested.
- **Whether the console lowers the rate on a weaker network.** The run was on the owner's network.
- **The audio rate.** The client does not record audio yet.
