# Phase 6: Audio (M5)

## Goal

Decode Opus and play it through `cpal`. This phase delivers the [Audio stream](../docs/features.md#audio-stream). The owner must run the acceptance test against the real console.

## Tasks

- [x] T65: Decision record for the current `opus` and `cpal` releases: versions, licences, maintenance state, and the native libraries each needs on Linux and on Windows.
- [ ] T66: Automated build: the native libraries that `audio` needs are installed on both runners.
- [x] T67: Audio receive in `transport`: each Opus packet with its timestamp.
- [x] T68: Opus decode in `audio`.
- [x] T69: Audio output in `audio` through `cpal`, on the default output device.
- [ ] T70: Audio and video sync: audio stays in sync with the video, and the client corrects clock drift.
- [ ] T71: Acceptance run: audio plays in sync with the video for 10 minutes without drift that a user can hear. Needs the owner. It needs something on the console that makes sound for 10 minutes: a game or a video, started with a controller paired with the console, or through the input of phase 7.

## Done when

- Audio plays in sync with the video for 10 minutes without drift that a user can hear.

## Open questions

- T70's live check and T71 need sound on the console for minutes. On 2026-12-10 the dashboard gave only notification sounds, and the client sends no input before phase 7. The owner decides: a controller paired with the console, or waiting for phase 7.

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-12-10 | Changed | T71 needs sound on the console for minutes, and an open question records how, from the owner's first listen. |
| 2026-12-10 | Changed | T69 done: the owner heard the console's sound. |
| 2026-12-10 | Changed | T67 and T68 done: audio receive in the transport and Opus decode. |
| 2026-12-10 | Changed | T65 done: `opus-pure` and `cpal`, as the owner decided. |
| 2026-12-10 | Added | Tasks T65 to T71 drafted. |
| 2026-12-10 | Created | Goal and done conditions from milestone M5 of the owner's handover. |
