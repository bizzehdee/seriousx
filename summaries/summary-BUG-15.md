# B15: No sound after a reconnect

## Spec

[spec-BUG-15](../specs/spec-BUG-15.md)

## Work carried out

1. **Counts.** `Received` in `crates/app/src/live_session.rs` has `audio_packets`, counted for each audio packet the transport gives. In `crates/app/src/play.rs`, the log line "the session ended" gives `audio_packets`, and `Sound` counts the packets it decoded and skipped and logs them in "the session's sound stopped" when the session ends. A new test in `crates/app/tests/record.rs` runs a scripted session with two audio packets and checks the count.
2. **Documents.** The bug entry says how to read the lines.

## Deviations from the spec

None.

## Verification

- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --workspace --all-targets --locked` and `cargo test --workspace --locked` pass on Windows: 572 tests passed, none failed.

## Not verified

- The new log lines in a live session.
- The cause of B15, which stays open until a silent session's log is read.

## Follow-up

- When B15 comes back: read "the session ended" and "the session's sound stopped" for the silent session in a `--verbose` log.
