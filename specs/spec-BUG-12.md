# BUG-12: The console's disconnect counts as a lost connection, and reconnect then never ends

## Source

- [B12](../tasks/bugs.md), found in the log of the owner's T96 check on 2026-12-11. The owner had used the console or another app when the first disconnect came.
- The owner's choice for the fix, 2026-12-11: handle the console's message and end the session as one ended by the streaming service; a lost connection gets 3 tries in all for a session, never reset.
- Reference: `research/sources/greenlight-ed35a59d/packages/player/src/client/lib/channel/message/handler.ts` lines 17 to 20 and 40 to 50: a `TransactionStart` or `Message` with the target `/streaming/sessionLifetimeManagement/serverInitiatedDisconnect` is answered with a `TransactionComplete` whose `content` is the JSON text of an empty text, with the message's `id` and `cv` `""`, and the player is closed.

## Behaviour

- **The console's disconnect.** On that message, the client sends the `TransactionComplete` on the message channel and ends the session with the ending `ByService`: the picker says "The streaming service ended the session.", and T96 does not reconnect. A message without an `id` is answered with none, and still ends the session.
- **Tries.** After a lost connection, a session started from the picker gets 3 tries in all. A try that shows a picture and loses it again uses one more; after the third, the client gives up. The picker's line becomes "The connection to the console was lost, and the client used its 3 tries to reconnect.", as a try may have worked for a while.

## Units of work

1. `crates/transport`: the reply message and the handling in `Handshake`, which reports that the console ended the session. Tests: the reply's text; the handshake answers the message with its `id` and reports the end; another target does not end it.
2. `crates/app/src/live_session.rs`: the session ends with `Ending::ByService` when the handshake reports it.
3. `crates/app/src/reconnect.rs`: the count is never reset within a session. Tests changed to it. `session_end.rs`: the line.
4. `docs/features.md`'s Stream recovery text and revision row; B12's entry; the summary.

## Done when

- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo test --workspace --locked` pass.
- The owner's check, with T96's: in a session from the window, the owner takes over on the console; the picker says the service ended the session, without reconnecting.
