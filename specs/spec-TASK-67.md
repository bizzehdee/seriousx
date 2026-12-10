# T67: Audio receive in `transport`

## Source

- Phase document: [Phase 6](../tasks/task_phase_6.md).
- [Audio desk check](../docs/decisions/m5-audio-desk-check.md#what-the-console-sends): the console sends Opus at 48 kHz, and the transport drops it today.

## Scope

In scope:

- `EncodedAudioPacket` in `core`: one Opus packet, its RTP time in units of 1/48000 second, when it arrived, and whether packets were lost before it.
- `TransportEvent::AudioPacket`: `WebRtcTransport` gives each packet of the audio section as it arrives, as it does video frames.
- The callers of the transport (`live_session`, the scripted test transports) ignore audio packets until T68 and T69 use them.

Out of scope:

- Decoding and playing (T68, T69).

## Done when

- The loopback test, whose console now sends Opus packets beside video, receives an audio packet with its bytes, a time on the 48 kHz clock and an arrival time.
- The checks pass on Windows and on Linux.
