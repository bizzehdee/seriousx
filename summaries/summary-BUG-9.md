# B9: A session that the console or the service ends shows no reason

## Spec

[spec-BUG-9](../specs/spec-BUG-9.md)

## Work carried out

- `crates/app/src/live_session.rs`: `Received.ending`, an `Ending` of `Stopped` (the default), `ByService` or `ConnectionLost`, set where the main loop ends.
- `crates/app/src/session_end.rs`: `after_stream` gives no line for `Stopped`, "The streaming service ended the session." for `ByService` and "The connection to the console was lost." for `ConnectionLost`.
- `crates/app/src/play.rs`: a session that ended without an error is `Ended::ByUser` only when it was stopped; otherwise the picker shows the line. The log line "the session was ended by the user" is now "the session ended", with the ending. `screens::Ended::Failed` is renamed `Ended::WithReason`.
- Tests: `after_stream` for each ending; in `crates/app/tests/record.rs`, a session whose connection closes ends as `ConnectionLost`, a session that the service ends ends as `ByService`, and the existing test of a session the caller ends checks `Stopped`. `crates/app/src/record.rs`'s tests fill the new field.
- `docs/features.md`, with a revision row.

## Deviations from the spec

- Not run on the console: the owner chose to close the bug on the tests. The text of the picker's line after a real console or service end is unverified.
- The regression tests were not run against the code before the fix: the field they check did not exist.
- The first run of the connection test failed because its mock service expected a keepalive, which a connection that closes at once never sends; the test now mounts the keepalive only where it is needed.

## Verification

- `cargo fmt --all --check` and `cargo clippy --workspace --all-targets --locked -- -D warnings` pass.
- `cargo test --workspace --locked`: 474 passed, 0 failed, 4 ignored (471 before; 3 new).

## Follow-up

None.
