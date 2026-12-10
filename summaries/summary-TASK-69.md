# T69 summary: audio output through `cpal`

Spec: [spec-TASK-69](../specs/spec-TASK-69.md). Code finished on 2026-12-10. Commit `de38d6f`. The owner has not heard the sound yet, so the task is not ticked.

## What was done

- `Playout` (`crates/audio/src/playout.rs`): starts at 40 ms waiting, plays silence and waits again when dry, drops the oldest beyond 200 ms, puts stereo on the first two device channels, and limits samples to ±1.
- `AudioOutput` and `AudioOutputError` (`output.rs`): the default output device at 48 kHz; the first of `f32`, `i16` and `u16` that the device offers with two or more channels, and for it the fewest channels. Stream errors are logged at `warn`.
- `live_session`: `FrameSink::take_audio`, a no-op unless a sink uses it; each `AudioPacket` goes to it.
- `play`: `Sound` holds the decoder and the output, opened when the live session starts; a failure to open leaves the session without sound, with a warning; a packet that does not decode is logged at `debug` and skipped.
- The `cpal` pin is in the workspace manifest.

## Checks

Run on 2026-12-10, each with exit code 0: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --workspace --all-targets --locked`, `cargo test --workspace --locked`.

| Machine | Tests passed | Failed |
|---|---|---|
| Windows | 343 | 0 |
| Linux (WSL) | 360 | 0 |

Nine tests are new, one of them ignored by default. `cargo test -p seriousx-audio -- --ignored` passed on Windows: the default output device opened and took samples. The Linux build is the first with `cpal`; it uses the `pkg-config` and `libasound2-dev` that the owner installed.

## Deviations from the spec

- The spec said that by hand the log names the device's format. The ignored test opened the device without a log, so the format used on this machine was not seen.

## Not verified

- The console's sound. The owner runs `seriousx play`.
- Opening a device on Linux: only the build and the tests without a device ran in WSL.
