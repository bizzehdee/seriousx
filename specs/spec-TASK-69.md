# T69: Audio output through `cpal`

## Source

- Phase document: [Phase 6](../tasks/task_phase_6.md).
- [Audio desk check](../docs/decisions/m5-audio-desk-check.md): `cpal` 0.18.2, approved; on Windows its WASAPI output converts any rate; on Linux it plays through ALSA.

## Scope

In scope:

- `Playout` in `audio`: the samples waiting to be played. It starts playing once 40 ms wait, falls back to waiting after it runs dry, plays silence while it waits, and drops the oldest samples beyond 200 ms. It puts the two channels on the first two of the device's channels and silence on any others.
- `AudioOutput` in `audio`: the system's default output device at 48 kHz, with the first sample format of `f32`, `i16` and `u16` that the device offers for two or more channels. A device that offers none of them, or no 48 kHz, is an error with the reason. Stream errors are logged.
- `FrameSink::take_audio`, which does nothing unless a sink uses it. `live_session` gives it each audio packet.
- `play` decodes each audio packet and gives its blocks to the output. A device that cannot be opened leaves the session without sound, with a warning. A packet that does not decode is logged and skipped.
- The `cpal` pin enters the workspace manifest.

Out of scope:

- Sync with the video and clock drift (T70). The choice of a device.

## Design

- The two buffer lengths are a judgement: 40 ms covers the gaps between packets on a good network, and 200 ms is the most that may wait before the sound falls behind. T70 replaces the fixed start with sync to the video.
- The callback holds the buffer's lock only to copy samples out.

## Done when

- Tests of `Playout`: silence until 40 ms wait; samples in order then; silence and waiting again after it runs dry; the oldest dropped beyond 200 ms; stereo into a device of one channel more. Tests of the format choice: `f32` preferred, `i16` next, a device without 48 kHz refused.
- By hand on Windows: the default device opens, and the log names its format.
- By the owner: the console's sound plays with `seriousx play`.
- The checks pass on Windows and on Linux.
