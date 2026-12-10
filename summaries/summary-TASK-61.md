# T61 summary: recovery in `pipeline`

Spec: [spec-TASK-61](../specs/spec-TASK-61.md). Finished on 2026-12-10. Commits `e1067e9` (`pipeline`) and `bd67133` (`play`).

## What was done

- `RecoveringDecoder`, `Decoded` and `RecoveryError` (`crates/pipeline/src/recovery.rs`): a keyframe request keeps the decoder; a failure moves to the next candidate that works, or builds the same decoder again once since its last picture; a further failure, or a decoder that cannot be built again, ends recovery with the decoder's name and the reason. Each step is logged at `warn`.
- `selection`: `select_decoder_from` gives the selected candidate's position; `Candidate::is_tried` holds the rule of which candidates are tried.
- `play`: `Screen` decodes through `RecoveringDecoder`, asks for a keyframe on `Decoded::KeyframeWanted`, and ends the session with `StreamFault::Recovery`.
- `Decoded` has a targeted `allow` of `clippy::large_enum_variant`, with the reason: it is returned once for each frame and used at once, and a box would add an allocation for each frame.

## Checks

Run on 2026-12-10, each with exit code 0: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --workspace --all-targets --locked`, `cargo test --workspace --locked`.

| Machine | Tests passed | Failed |
|---|---|---|
| Windows | 312 | 0 |
| Linux (WSL) | 329 | 0 |

Seven tests are new. `cargo clippy -p seriousx-pipeline --all-targets --no-default-features -- -D warnings` passed. By hand on Windows, `seriousx play --decoder=test-pattern --verbose` ran for six seconds under `timeout` and logged the selection without an error.

## Deviations from the spec

- One test more than the spec names: a decoder that cannot be built again ends recovery with the reason of its probe.

## Not verified

- A live decoder fault. None has happened; T97 adds a forced one.
- The owner's live run after this change.
