# T142: The overlay's figures in the log

## Source

- Phase document: [Phase 10](../tasks/task_phase_10.md). The owner asked on 2026-12-11, during T141: "--verbose should log the F3 values to the log every N seconds (however long N needs to be, to be realistic, but useful, is up to you)".

## Behaviour

- Every 5 seconds of a stream, one debug line, `overlay figures`, written only with `--verbose`, whether the overlay is shown or not.
- Its fields: the frames per second; the mean and the largest delay of each stage (decode, present, total) over the 5 seconds; the mean bitrate in Mbit/s; the resolution; the sound's buffer in milliseconds and its underruns, when there is sound. A field without a value is left out.
- N is 5 seconds: one line a second would be 3,600 lines an hour, written on the stream's thread; at 5 seconds there are 720, and keeping each stage's largest delay over the 5 seconds keeps a hitch of one frame in sight (for B21).

## Units of work

1. `crates/app/src/overlay_log.rs`: `OverlayLog` gathers the overlay's summaries and gives the figures every 5 seconds. Tests: nothing before 5 seconds; the mean and worst delay over 5 seconds with one hitch; a fresh start after each line.
2. `crates/app/src/play.rs`: feeds each summary, with the bitrate and the resolution, and logs the figures; `PlayoutStats::level_ms` in `crates/audio`.
3. `docs/features.md`.

## Done when

- The tests and the Windows and WSL checks pass, and a test-pattern run with `--verbose` logs the line every 5 seconds.
