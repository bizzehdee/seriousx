# T56 summary: `--decoder`, `--renderer` and `--present-mode`

Spec: [spec-TASK-56](../specs/spec-TASK-56.md). Finished on 2026-12-10. Commit `07ce1e1`, together with T52.

## What was done

- The options of `seriousx play` in `crates/app/src/cli.rs`, with `PresentModeArg` for the four present modes.
- [Features](../docs/features.md): the options; backend selection is in progress.

## Checks

The four commands of the workspace passed with exit code 0 on Windows (293 tests) and on Linux (WSL) (310 tests), none failed. Three parsing tests are new.

By hand on Windows: `seriousx play --decoder=no-such-decoder` ended with "no decoder is named no-such-decoder; the decoders are: test-pattern" and exit code 1. With `--present-mode=immediate` the log showed `present_mode=Immediate` from the renderer.

## Deviations from the spec

- One commit with T52.

## Not verified

- Whether the present modes differ on screen. The overlay of T62 will show the delay of each.
