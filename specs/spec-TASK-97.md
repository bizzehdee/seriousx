# T97: An option that forces a decoder error

## Source

- Phase document: [Phase 10](../tasks/task_phase_10.md): an option that forces a decoder error, for the recovery test of T101.
- The owner's choices on 2026-12-11: a flag that forces the error every N seconds; the error is a decoder failure, the kind that recovery answers by replacing or rebuilding the decoder.

## Behaviour

- `seriousx play --force-decoder-error <SECONDS>`, 5 to 3600: from the first picture, every that many seconds, the next frame given to the decoder fails as if the decoder could not go on (`DecodeError::Failed`, "forced by --force-decoder-error"). `RecoveringDecoder` recovers as from a real failure: the next decoder that works takes over, or, when none remains, the decoder is built again; then a keyframe is asked for.
- The time is that of the frames' arrival, so the schedule follows the stream.
- Only `play` has the flag, and neither the settings window nor `seriousx.toml`: it is for tests. The log warns at the start that failures are forced, and each forced failure is logged as the decoder's failure is today.
- 5 seconds is the least: recovery builds a decoder again only once until it gives a picture, so failures closer than a recovery would end the session; the flag is for proving recovery, not for ending it.

## Units of work

1. `crates/pipeline/src/recovery.rs`: `RecoveringDecoder::forcing_failures(every)` and the schedule in `submit`. Tests: no failure before the first picture's time plus N; one at it, recovered, and the next N seconds later; the decoder in use changes, or is built again, as for a real failure.
2. `crates/app`: `--force-decoder-error` on `play`, `PlayOptions.force_decoder_error`, `Screen::new` applies it, the warning. Tests: the flag's range.
3. `docs/features.md` (Stream recovery, Command-line tool), revision rows.

## Done when

- The tests and the Windows and WSL checks pass.
- A test-pattern run with `--force-decoder-error 5` logs the forced failures and keeps showing pictures.
