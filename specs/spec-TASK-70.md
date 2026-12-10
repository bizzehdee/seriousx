# T70: Audio and video sync

## Source

- Phase document: [Phase 6](../tasks/task_phase_6.md): "audio stays in sync with the video, and the client corrects clock drift".
- [Architecture](../docs/architecture.md#data-path-during-a-stream): video is presented as soon as it is decoded.

## Scope

In scope:

- Sync by a short, steady audio delay. The picture is shown as soon as it arrives; the sound waits in the playout buffer, held at 40 ms. Audio and video of one moment leave the console together and arrive together, so the sound trails the picture by that 40 ms and the output device's own delay. Lagging sound is far less noticeable than leading sound, and 40 ms is well inside what viewers accept.
- Drift: the console's audio clock and the sound card's clock differ slightly, so a buffer fed at one rate and played at the other fills up or runs dry over minutes. `Playout` measures its level, smoothed over about a second, and plays slightly faster when it holds more than 40 ms and slightly slower when it holds less, by at most 0.5 %. It resamples by linear interpolation between neighbouring samples, so no sample is dropped or repeated. A change of 0.5 % in pitch cannot be heard.
- The overlay gains a line with the audio buffer's level and the playback rate.

Out of scope:

- Sync from the console's RTCP sender reports, which would also correct an offset that the console itself adds between sound and picture. No run has shown such an offset. If T71 hears one, it is a task of its own.
- The output device's own delay is not measured.

## Done when

- Tests of `Playout`: fed and played at the same rate, the level stays at 40 ms and the rate at 1; fed 0.2 % faster than played for a simulated minute, the level stays within 10 ms of 40 ms instead of growing to the 200 ms limit; fed 0.2 % slower, it never runs dry after the start; a steady signal comes out unchanged by the interpolation; the existing tests pass.
- The overlay shows the audio line in a live run (the owner).
- The checks pass on Windows and on Linux.
