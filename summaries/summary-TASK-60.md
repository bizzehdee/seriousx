# T60 summary: keyframe request on demand

Spec: [spec-TASK-60](../specs/spec-TASK-60.md). Finished on 2026-12-10. Commit `0d30f4e`.

## What was done

- `live_session`: `FrameSink::take` returns `Wants` (`Nothing` or `Keyframe`). On `Keyframe` the loop sends the control-channel request at once when the handshake is complete and no request went out in the last 500 ms (`MIN_KEYFRAME_REQUEST_GAP`), and restarts the periodic timer. The periodic request and the asked-for one share one function.
- `record`'s sink returns `Wants::Nothing`. `play`'s sink asks when its decoder needs a keyframe.

## Checks

Run on 2026-12-10, each with exit code 0: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --workspace --all-targets --locked`, `cargo test --workspace --locked`.

| Machine | Tests passed | Failed |
|---|---|---|
| Windows | 305 | 0 |
| Linux (WSL), on the state with T61 | 329 | 0 |

Two tests are new: one request for two asks within 500 ms, and no request before the handshake is complete.

## Deviations from the spec

- The spec named three tests; the first two of them are one test, since one session with two frames shows both the request at once and the single request.
- The spec of T61 went into this task's commit.
- `record`'s test sink changed beyond its return type: it gained the `asks` field for the new tests.

## Not verified

- That the console answers an asked-for request as quickly as a periodic one. Only a live run with a decoder error shows it; T97 in phase 10 adds a forced error.
