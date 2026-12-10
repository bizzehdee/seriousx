# B9: A session that the console or the service ends shows no reason

## Source

- Bug: [B9](../tasks/bugs.md#b9-a-session-that-the-console-or-the-service-ends-shows-no-reason).
- Features served: [User interface](../docs/features.md#user-interface).
- T81's choice by the owner: one plain line on the picker says why a session ended, and none when the user ended it.

## Diagnosis

Read from the code, not run. `run_live`'s main loop ends without an error in three ways: `until` ends (the window closes, or "End session"); a keepalive answer says the streaming service ended the session; or the transport reports `Closed`, which `WebRtcTransport` does when the ICE connection is disconnected or the connection is no longer alive. `Received` does not say which, and T81's `run_screens` takes every session that ended without an error as ended by the user.

## Fix

1. `crates/app/src/live_session.rs`: `Received` gains `ending`, an `Ending` of `Stopped` (the default: `until` ended), `ByService` or `ConnectionLost`, set where the loop ends.
2. `crates/app/src/session_end.rs`: `after_stream` gives the picker's line for an ending: none for `Stopped`; "The streaming service ended the session." for `ByService`; "The connection to the console was lost." for `ConnectionLost`.
3. `crates/app/src/play.rs`: a session that ended without an error is `Ended::ByUser` only when it was stopped; otherwise the picker shows the line, and the log says how it ended. `screens::Ended::Failed` is renamed `Ended::WithReason`, since a session that the service ends has not failed.
4. Tests: `after_stream` for each ending; that the loop reports `ConnectionLost` when the transport reports `Closed` and `Stopped` when `until` ends, with the test transport of `live_session`'s tests if it allows, and otherwise unit 2's tests only.
5. `docs/features.md`, with a revision row.

## Done when

- The tests pass, and `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo test --workspace --locked` pass.
- The owner's check, if the owner can make it: in a session started with `seriousx`, turn the console off from its own power menu; the picker shows "The connection to the console was lost." or "The streaming service ended the session.". If the owner cannot, the fix is closed on the tests, labelled as not run on the console.
