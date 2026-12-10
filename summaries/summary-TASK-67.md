# T67 summary: audio receive in `transport`

Spec: [spec-TASK-67](../specs/spec-TASK-67.md). Finished on 2026-12-10. Commit `74b29d5`.

## What was done

- `core`: `EncodedAudioPacket` and `TransportEvent::AudioPacket`.
- `transport`: the offer keeps the audio section's `Mid`; `WebRtcTransport` gives each packet of that section as an `AudioPacket`, with `str0m`'s RTP time, the arrival time and its `contiguous` flag.
- The loopback test's console sends an Opus packet with each video frame; the test checks the bytes, the 48 kHz time and the arrival time.

## Checks

Run on 2026-12-10, each with exit code 0: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --workspace --all-targets --locked`, `cargo test --workspace --locked`.

| Machine | Tests passed | Failed |
|---|---|---|
| Windows | 328 | 0 |
| Linux (WSL), on the state with T68 | 351 | 0 |

No test is new; the loopback test checks audio as well.

## Deviations from the spec

None.

## Not verified

- The console's own audio packets: no live run since this change.
