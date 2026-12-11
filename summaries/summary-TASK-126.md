# T126: An own log writer

## Spec

[spec-TASK-126](../specs/spec-TASK-126.md)

## Work carried out

1. **Writer.** `crates/app/src/logging.rs`: `LineWriter`, a `tracing::Subscriber` with the same filter as before (targets starting with `seriousx`, WARN or, with `--verbose`, DEBUG), which it gives `tracing` per call site and as the highest level. Each kept event becomes one line, written in one call under standard error's lock. Spans get an ID and are ignored. `utc_time::log_stamp_utc` gives the time with microseconds. `tracing-subscriber` left the pins, the app's dependencies and `Cargo.lock`, with `sharded-slab` and `thread_local`.
2. **Tests.** The two filter tests, rewritten against `Filter`; a line's layout with a quoted string field and a number field; a field given with `%` written without quotes; a filtered message, of the client and of a library, writes nothing; two events give two lines; the time stamp.
3. **Documents.** The Logging row of `docs/stack.md`.

## Deviations from the spec

None.

## Verification

- The checks pass on Windows: 580 tests passed, none failed.
- `seriousx play --decoder=test-pattern --verbose` on Windows wrote seven lines such as `2026-12-11T10:05:18.187204Z  INFO seriousx_pipeline::graphics: GPU selected adapter=NVIDIA RTX PRO 500 Blackwell Generation Laptop GPU video_decode=true`, with no colour codes.
- Linux: run with T127, in its summary.

## Not verified

- Lines of two threads written at the same moment: the single locked write is read from the code, not tested.

## Follow-up

None.
