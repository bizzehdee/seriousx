# T51 summary: `decoder-test-pattern`

Spec: [spec-TASK-51](../specs/spec-TASK-51.md). Finished on 2026-12-10. Commit `6873843`.

## What was done

- `colour_bars` (`crates/decoder-test-pattern/src/colour_bars.rs`): a picture of 1280 by 720 pixels with eight colour bars, moved to the right by 8 pixels for each picture. The pattern is back at its start after 160 pictures.
- `TestPatternDecoder` (`decoder.rs`): one picture for each submitted frame. It holds at most one.
- `TestPatternBackend` (`backend.rs`): the name `test-pattern`; its probe always succeeds.
- The crate forbids unsafe code in its own source.

## Checks

Run on 2026-12-10, each with exit code 0: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --workspace --all-targets --locked`, `cargo test --workspace --locked`.

| Machine | Tests passed | Failed |
|---|---|---|
| Windows | 269 | 0 |
| Linux (WSL) | 286 | 0 |

Thirteen tests are new.

## Deviations from the spec

None.

## Not verified

- The colours on a screen. The values of the bars were worked out by hand from the BT.709 formulas; no renderer has shown them yet (T53).
