# T96: Reconnect

## Source

- Phase document: [Phase 10](../tasks/task_phase_10.md): after the connection drops, the client restores the stream without a restart of the client.
- The owner's choices, 2026-12-11: reconnect automatically, up to 3 tries a few seconds apart, then the picker with the reason; only after the connection to the console is lost, not when the streaming service or the user ends the session.
- B9 gave the session's ending: `Ending::ConnectionLost` when the transport reports the connection closed.
- Features served: [Stream recovery](../docs/features.md#stream-recovery).

## Behaviour

- **When.** A session that has shown a picture and then ends with the connection lost is started again on the same console, as a new session. A session that ends any other way, or that never showed a picture, is not.
- **Tries.** Up to 3 tries, each 3 seconds after the end of the one before. A try that fails before its first picture, by an error or a lost connection, uses one; a try that shows a picture is a working session again, and a later drop gets 3 tries anew.
- **Screen.** During the wait and the try, the loading screen, with "Reconnecting to <console>, try <n> of 3" beneath "Loading", and the try's start stages as T118 shows them. Closing the window stops the reconnecting; "End session" works again once a picture shows, as on any start.
- **End.** After the third failed try, the picker says "The connection to the console was lost, and 3 tries to reconnect failed.", with the stage the last try reached, as T118 does for a start.
- **Recording.** A recording stops when the connection is lost, as at any session end; reconnecting does not start it again.
- **Log.** Each try and its outcome, without the console's name.

## Units of work

1. **Policy.** New `crates/app/src/reconnect.rs`: the count of tries and the decision after each session or try, from its ending, whether it failed, and whether it showed a picture. Tests: a drop after a picture reconnects; no picture, the user's or the service's end does not; a failed try uses one, the third ends; a try with a picture resets the count.
2. **Loop.** `play.rs`: the screens loop runs the session again as the policy says, with the wait and the screen above, and the reason after the last try. `session_end.rs`: the line for failed tries.
3. **Documents and owner check.** `docs/features.md` with a revision row. The owner, on Linux: in a session, turns the PC's network off for about 10 seconds and on again; the loading screen shows "Reconnecting", and the stream comes back without a restart. With the network off for longer than the tries take, the picker shows the line above. Done when the owner reports it.

## Done when

- The tests pass, and `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo test --workspace --locked` pass.
- The owner's check above is reported.
