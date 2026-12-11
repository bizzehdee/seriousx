# T144: Audio Catch Up

## Spec

[spec-TASK-144](../specs/spec-TASK-144.md)

## Work carried out

1. **Audio.** `crates/audio/src/playout.rs`: `CatchUp` (`Drop`, the default, and `SpeedUp`); `Playout::new(catch_up)`; when more than 100 ms waits, `Drop` drops the oldest samples down to 40 ms and `SpeedUp` plays at 1.05 until no more than 45 ms waits; `PlayoutStats::catch_ups` counts them. `AudioOutput::open_default` takes the catch-up.
2. **App.** `[audio] catch_up` (`drop`, `speed-up`) in `config.rs`; `config_edit` writes it, and nothing for the default; the settings window's "Audio Catch Up" row with "Drop Late Audio" and "Speed Up Audio"; `--audio-catch-up` of `play`; `PlayOptions.audio_catch_up`, set by a save for the next session; the session's sound opens with it; T142's log line gives `audio_catch_ups`.
3. **Docs.** `docs/features.md` (Audio stream, Settings window), `docs/data.md`.

## Deviations from the spec

- The spec said 135 ms too much plays away in about 3 seconds at 5 %; that holds, and the test checks a smaller case (about 55 ms in about 1.1 seconds).
- Two existing playout tests built a backlog over 100 ms to test other things; they now use `SpeedUp`, which keeps the samples, so that they test what they did before.

## Verification

- New tests: nothing caught up at 100 ms; Drop brings 100 ms plus 500 samples down to 40 ms at once and counts one; Speed Up plays at 1.05 until 45 ms, then returns to the gentle rate; the file's and the flag's names; the settings window's names; saving writes the key and the default none.
- Windows checks passed (642 tests); WSL checks passed (666 tests).

## Not verified

- A live session with a system sound, with each choice: the owner's check.

## Follow-up

None.
