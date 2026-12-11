# B15: No sound after a reconnect

## Source

- Bug: B15 in [Bugs](../tasks/bugs.md). The owner's second run with a reconnect had sound, and its log showed the output opened in both sessions with no warning, so B15 comes and goes. Candidate 1 did not happen in that run.

## Scope

In scope:

- Log lines that tell candidates 2 and 3 apart the next time the session after a reconnect has no sound:
  - the number of audio packets the transport gave the session, in the log line "the session ended" (`crates/app/src/play.rs`), from a new count in `Received` (`crates/app/src/live_session.rs`);
  - when the session's sound stops, the number of packets decoded into sound for the output and the number skipped as undecodable, in a new log line "the session's sound stopped".
- A test that `run_live` counts the audio packets.

Out of scope:

- A fix: the cause is not known.
- The audio packet count in the output of `record` and `play`, which print frame counts only.

## Units of work

1. **Counts.** `Received` gains `audio_packets`, counted for each audio packet. `Sound` in `play.rs` counts the packets it decoded and skipped, and logs both when the session's sound stops. The log line "the session ended" gives `audio_packets`. Test: a scripted session with two audio packets gives `audio_packets` 2. Done when the test passes.
2. **Documents.** The bug entry names the new lines and how to read them: no packets points to candidate 2; packets decoded with no sound points to candidate 3.

## Done when

- The test passes, and `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --workspace --all-targets --locked` and `cargo test --workspace --locked` pass on Windows.
- B15 stays open until a silent session's log is read.
