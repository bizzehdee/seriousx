# T70 summary: audio and video sync

Spec: [spec-TASK-70](../specs/spec-TASK-70.md). Finished on 2026-12-10. Commit `324c4be`.

## What was done

- `Playout` (`crates/audio/src/playout.rs`): smooths its level over one second and sets the playback rate to 1 + 0.5 × (level error in seconds), at most ±0.5 %, so that the level stays at 40 ms. Samples between are found by linear interpolation. It counts underruns after the start.
- `PlayoutStats` and its overlay line; `AudioOutput::stats`.
- `play`: the overlay gains the audio line, once a second with the delay figures.

## Checks

Run on 2026-12-10, each with exit code 0: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --workspace --all-targets --locked`, `cargo test --workspace --locked`.

| Machine | Tests passed | Failed |
|---|---|---|
| Windows | 349 | 0 |
| Linux (WSL) | 366 | 0 |

Six tests are new. In a simulated minute the smoothed level stays within 10 ms of 40 ms when fed at the device's rate, 0.4 % faster and 0.4 % slower, with no sample dropped and no underrun.

Three tests first failed, each from a fault in the test, not the buffer. Candidates: the controller, or how the tests measured. (1) The steady and slow runs gave 30 ms where 40 ms was expected: the tests sampled the level after each play-out, which sits half a packet below the level that the controller holds and measures before it. They now sample the smoothed level. (2) The test that the drift would overflow without correction claimed that 0.2 % of a minute exceeds the buffer's room; it is 120 ms against 160 ms. The drift tests now use 0.4 %.

By the owner on Windows, 2026-12-10, after `seriousx play`: the console's notification sound plays. Sync could not be judged: on the dashboard, without input, nothing else makes a sound. The live check needs either a controller paired with the console, or the input of phase 7.

By the owner on Windows, 2026-12-10, after about 10 minutes of `seriousx play` with a controller and a game or video with sound: "Stays in sync". This is also the run of T71.

## Deviations from the spec

- The spec named 0.2 % drift; the tests use 0.4 %, which a minute of would overflow or run dry without correction.

## Not verified

- An offset that the console itself puts between sound and picture. Only RTCP sender reports would show it; T71 is the owner's listen for one.
- The output device's own delay, which adds to the 40 ms.
