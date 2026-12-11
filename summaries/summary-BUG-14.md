# B14: Reconnect never gives up when each try shows a picture and then drops

## Spec

[spec-BUG-14](../specs/spec-BUG-14.md)

## Work carried out

1. **Policy.** `crates/app/src/reconnect.rs`: `Outcome` has `shown_for`, the time since the first picture, in place of `picture_shown`. The count starts again only when that time is 60 seconds or more (`STEADY`). The fixed 3-second `GAP` is replaced by `gap(number)` from a table of 5, 15 and 30 seconds, and `TRIES` is the table's length. Three tests are new: quick drops after a picture give up after 3 tries (B14's case), a drop 1 ms short of steady uses a try, and the gaps back off. T96's test that any picture resets the count now checks a steady drop instead.
2. **Loop.** `crates/app/src/play.rs`: the screen keeps `picture_at`, the time of its first picture, cleared at each session's start; the loop passes the time since then to the policy, and `wait_to_reconnect` waits the try's gap.
3. **Documents.** The Stream recovery section of `docs/features.md`, with a revision row; the B14 entry.

## Deviations from the spec

None.

## Verification

- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --workspace --all-targets --locked` and `cargo test --workspace --locked` pass on Windows: 568 tests passed, none failed.

## Not verified

- The Linux checks: not run for this change, which has no platform-specific code.
- A live run: two clients on one console ending in "gave up" on both, and a real drop that recovers. The owner's check.

## Follow-up

None.
