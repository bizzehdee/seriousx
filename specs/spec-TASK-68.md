# T68: Opus decode in `audio`

## Source

- Phase document: [Phase 6](../tasks/task_phase_6.md).
- [Audio desk check](../docs/decisions/m5-audio-desk-check.md): Opus at 48 kHz, two channels, in-band FEC; the owner chose `opus-pure` 0.2.6.

## Scope

In scope:

- `AudioDecoder` in `audio`: turns each `EncodedAudioPacket` into blocks of interleaved stereo samples at 48 kHz, each with the RTP time of its first sample and the arrival time of its packet.
- Loss, found from the RTP times: a gap of up to 200 ms is filled, its last packet's length from the FEC data in the packet that arrived (concealment where it carries none) and the rest by concealment; a longer gap is not filled, and the decoder starts afresh from the packet. A packet older than the last one is dropped.
- Errors of `opus-pure` become an `AudioDecodeError`. The caller decides whether a bad packet ends anything; T69 logs it and goes on.
- The `opus-pure` pin enters the workspace manifest.

Out of scope:

- Output and sync (T69, T70).

## Design

- Samples are `f32`. `opus-pure` can give values a little past ±1; the output stage of T69 limits them.
- The gap limit, 200 ms, is a judgement: a longer loss is a break in the stream rather than a lost packet, and filling it with a guess would delay the sound that follows.

## Done when

- Tests with packets that `opus-pure`'s encoder makes: each packet gives a block of its length at its time; a lost packet gives a filled block before the next one, marked as such; a gap over the limit is not filled; an old packet is dropped; a packet that is not Opus gives an error and the next good packet decodes.
- The checks pass on Windows and on Linux.
