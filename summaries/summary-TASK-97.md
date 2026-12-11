# T97: An option that forces a decoder error

## Spec

[spec-TASK-97](../specs/spec-TASK-97.md)

## Work carried out

1. **Pipeline.** `RecoveringDecoder::forcing_failures(every)`: from the first picture, the frame that arrives once `every` has passed fails as `DecodeError::Failed("forced by --force-decoder-error")`, and `recover` answers as for a real failure. The next failure is timed from the last forced one, so that a pause in the stream cannot bring two failures one frame apart.
2. **Hidden options.** As the owner asked during the work, an option purely for debugging is left out of the help and the README: `OptSpec` has `hidden`, the help skips such options, and they are parsed as any other. The repository has no README.
3. **App.** `--force-decoder-error <SECONDS>` (5 to 3600, hidden) on `play`; `PlayOptions.force_decoder_error`; `Screen::new` applies it.
4. **Docs.** `docs/features.md` (Stream recovery).

## Deviations from the spec

- Hidden options were not in the spec; the owner asked for them while T97 was built.
- The spec said "every N seconds from the first picture"; the schedule runs from each forced failure instead, for the reason above.

## Verification

- Tests: failures every 5 seconds from the first picture, recovered by the next decoder and then by building it again; after a pause, one failure and the next one 5 seconds later; none without the option; the flag's range and that the help leaves it out; a hidden option parsed but not in the help.
- `seriousx play --decoder test-pattern --force-decoder-error 5` for 14 seconds on Windows: two forced failures 5 seconds apart, each followed by "the decoder was built again", and about 61 frames per second throughout.
- Windows checks passed (650 tests); WSL checks passed (674 tests).

## Not verified

- A live stream with the GPU decoder, where recovery may hand over to FFmpeg: T101's run.

## Follow-up

- Whether `record --capture` is purely for debugging, and so should also be hidden: asked of the owner.
