# T68 summary: Opus decode in `audio`

Spec: [spec-TASK-68](../specs/spec-TASK-68.md). Finished on 2026-12-10. Commit `c86d268`.

## What was done

- `AudioDecoder`, `AudioBlock`, `AudioDecodeError`, `SAMPLE_RATE` and `CHANNELS` (`crates/audio/src/decoder.rs`): 48 kHz stereo `f32` samples from `opus-pure`. A gap found from the RTP times, up to 200 ms, is filled: the last packet's length from the next packet's FEC data, the rest by concealment in 20 ms steps. A longer gap starts the decoder afresh; an older packet is dropped.
- The `opus-pure` pin is in the workspace manifest.

## Checks

Run on 2026-12-10, each with exit code 0: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --workspace --all-targets --locked`, `cargo test --workspace --locked`.

| Machine | Tests passed | Failed |
|---|---|---|
| Windows | 334 | 0 |
| Linux (WSL) | 351 | 0 |

Six tests are new. They use packets of a 440 Hz tone that `opus-pure`'s encoder makes.

## Deviations from the spec

None.

## Not verified

- Whether the FEC data is used: the test packets are CELT, which carries none, so `decode_fec` conceals there. The console's packets are not known to be SILK or hybrid.
- The sound: nothing is played until T69.
