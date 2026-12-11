# T144: Audio Catch Up

## Source

- Phase document: [Phase 10](../tasks/task_phase_10.md). From bug [B21](../tasks/bugs.md): after a system sound on the Windows laptop, the game's sound ran up to 135 ms behind the picture for about 30 seconds, because the playout catches up only by playing at most 0.5 % fast.
- The owner's choices on 2026-12-11: "offer it as an option, defaulting to drop"; the setting "Audio Catch Up" with the options "Drop Late Audio" (the default) and "Speed Up Audio"; the key `[audio] catch_up` with the values `drop` and `speed-up`; the flag `--audio-catch-up`.

## Behaviour

- The playout keeps 40 ms of sound waiting, as now. When more than 100 ms waits (`CATCH_UP_LEVEL`), the sound is late:
  - **Drop Late Audio.** The oldest samples are dropped at once, down to 40 ms: a short skip, and the sound is back in sync.
  - **Speed Up Audio.** The sound plays 5 % fast until no more than 45 ms waits, then the gentle rate change takes over again: 135 ms too much plays away in about 3 seconds, with a slight rise in pitch while it does.
- 100 ms is two and a half times the level, above the jitter of packets that the log shows (the smoothed level stays within a millisecond of 40 ms), and below the 200 ms cap that drops samples today.
- Each catch-up is counted; the overlay's log line of T142 gives the count (`audio_catch_ups`).
- The settings window's choice applies from the next session, as the scaling filter does; the flag replaces the key for one run.

## Units of work

1. `crates/audio`: `CatchUp` (`Drop`, `SpeedUp`), `Playout::new(catch_up)`, the catch-up in `fill`, the count in `PlayoutStats`; `AudioOutput::open_default(catch_up)`. Tests: no catch-up at or under 100 ms; Drop brings the level to 40 ms and counts one; Speed Up plays 5 % fast until 45 ms, then the normal rate; drift correction unchanged below 100 ms.
2. `crates/app`: `[audio] catch_up` in `config.rs`, `config_edit`, the settings window's row, `--audio-catch-up` of `play`, `PlayOptions`, `Sound::open`, the count in the log line.
3. `docs/features.md`, `docs/data.md`, revision rows.

## Done when

- The tests and the Windows and WSL checks pass.
- The owner's check: after a system sound in a live session, the sound is back in sync at once with "Drop Late Audio".
