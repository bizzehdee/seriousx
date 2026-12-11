# T126: An own log writer

## Source

- Phase document: [Phase 10](../tasks/task_phase_10.md). The owner's decision in T106 ([record](../docs/decisions/t106-crate-review.md)): an own log writer in place of `tracing-subscriber`, keeping the filter that writes only the workspace's messages.

## Behaviour

- `crates/app/src/logging.rs` implements `tracing::Subscriber` itself:
  - **Filter.** An event is written only when its target starts with `seriousx` and its level is at most WARN, or DEBUG with `--verbose`; the same rule as now, and a privacy control: the libraries' messages may hold tokens or addresses. The subscriber tells `tracing` its interest per call site and its highest level, so that a filtered message costs nothing.
  - **Line.** One line per event on standard error: the UTC time with microseconds (`2026-12-11T08:43:05.264619Z`), the level right-aligned in five characters, the target, a colon, the message, then each field as `name=value`. String fields are quoted and others written as `tracing` gives them, as `tracing-subscriber` does. No colours. The line is written in one call, so lines from two threads do not mix.
  - **Spans.** The workspace creates none; a span gets an ID and is otherwise ignored.
  - A second `init` keeps the first, as now.
- `utc_time.rs` gains the stamp with microseconds.
- `tracing-subscriber` leaves the pins, the app's dependencies and `Cargo.lock`.

## Units of work

1. **Writer.** Write it, with tests: the filter's existing cases; a line's layout for a message with a string field and a number field; a filtered message writes nothing; the time stamp. Done when the workspace checks pass on Windows and Linux.
2. **Documents.** `docs/stack.md`, if it names `tracing-subscriber`; `docs/observability` sections if any.

## Done when

- The checks pass on both systems, `tracing-subscriber` is gone from `Cargo.lock`, and a `--verbose` run of the test pattern writes lines in the layout above.
