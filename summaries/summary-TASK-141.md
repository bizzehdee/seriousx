# T141: Bitrate and resolution in the latency overlay

## Spec

[spec-TASK-141](../specs/spec-TASK-141.md)

## Work carried out

1. `crates/pipeline/src/data_rate.rs`: `DataRate` counts encoded video bytes and gives bits per second per period; `bitrate_line` and `resolution_line` give the overlay's text, `bitrate   12.3 Mbit/s` and `resolution 1920×1080`.
2. `crates/app/src/play.rs`: every encoded frame given to the decoder is counted; with each summary of the delay meter, the two lines join the overlay after the frames per second and before the audio line.
3. `docs/features.md`.

## Deviations from the spec

- None.

## Verification

- Tests of the rate, the fresh start, no rate before any byte, and the lines' text.
- Windows checks passed (636 tests); WSL checks passed (660 tests).
- A test-pattern run gave `resolution=1280x720` and a bitrate of 0 in the log of T142: the test pattern sends no encoded data.

## Not verified

- Both lines in a live session, on screen.

## Follow-up

None.
