# B14: Reconnect never gives up when each try shows a picture and then drops

## Source

- Bug: B14 in [Bugs](../tasks/bugs.md).
- The owner's choices, 2026-12-11: at most 3 automatic retries, with a timed backoff of 5, 15 and 30 seconds; the count starts again only after a session has stayed connected for 60 seconds.
- T96 ([spec](spec-TASK-96.md)) built reconnect with 3 tries 3 seconds apart, and a count that starts again after any picture.

## Behaviour

- **Count.** A drop after a picture starts the retries. Each retry that fails before a picture, and each retry that drops less than 60 seconds after its first picture, uses one of the 3. A session or retry that drops 60 seconds or more after its first picture is a steady session again: its drop gets 3 retries anew.
- **Backoff.** Retry 1 starts 5 seconds after the drop, retry 2 15 seconds after the end of retry 1, retry 3 30 seconds after the end of retry 2.
- **End.** After 3 retries, the next failure or drop gives up, and the picker says so, as T96 does now.
- Unchanged: what starts a series (a lost connection after a picture), the endings that are not reconnected (the user's, the streaming service's), the screen, the log and the recording.

## Units of work

1. **Policy.** `crates/app/src/reconnect.rs`: `Outcome` gains how long the session stayed connected after its first picture; the count starts again only after 60 seconds; the gap before each retry comes from a table of 5, 15 and 30 seconds. Tests: a drop sooner than 60 seconds after the picture uses a retry; the 4th quick drop in a row gives up; a drop after 60 seconds starts the count again; the gap of each retry. The existing tests keep their meaning.
2. **Loop.** `crates/app/src/play.rs`: the screen keeps when its first picture showed; the loop passes the time since then to the policy, and waits the retry's gap.
3. **Documents.** The Stream recovery section of `docs/features.md`, with a revision row; the bug entry.

## Done when

- The tests pass, and `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --workspace --all-targets --locked` and `cargo test --workspace --locked` pass on Windows.
- Unverified until the owner runs it: two clients on one console end in "gave up" on both.
