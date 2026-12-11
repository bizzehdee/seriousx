# T142: The overlay's figures in the log

## Spec

[spec-TASK-142](../specs/spec-TASK-142.md)

## Work carried out

1. `crates/app/src/overlay_log.rs`: `OverlayLog`, every 5 seconds, gives the frames per second, each stage's mean and largest delay, the mean bitrate and the last resolution.
2. `crates/app/src/play.rs`: `log_figures` writes them as the debug event `overlay figures`, with the sound's buffer and underruns when there is sound; empty values are left out. `PlayoutStats::level_ms` in `crates/audio/src/playout.rs` gives the buffer in milliseconds, which the overlay's audio line now uses too.
3. `docs/features.md`.

## Deviations from the spec

- The spec was written after the work began: the owner asked for it while T141 was being built.

## Verification

- Tests of `OverlayLog`: nothing before 5 seconds; the mean and a 40 ms hitch kept over 5 seconds; a fresh start.
- A 12-second test-pattern run with `--verbose` logged two lines, 5 seconds apart, for example `frames_per_second=61.0 decode_mean_ms=0.2 decode_max_ms=0.8 present_mean_ms=1.5 present_max_ms=2.6 total_mean_ms=1.7 total_max_ms=3.2 bitrate_mbit=0.0 resolution=1280x720`. The first line's largest delay, about 210 ms, is the stream's first picture.
- Windows checks passed (636 tests); WSL checks passed (660 tests).

## Not verified

- The line in a live session, with sound.

## Follow-up

- B21: a `--verbose` log of a session with a hitch now shows which stage it is in.
