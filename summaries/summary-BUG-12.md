# BUG-12: The console's disconnect counts as a lost connection, and reconnect then never ends

## Spec

[spec-BUG-12](../specs/spec-BUG-12.md)

## Work carried out

1. **Transport.** `handshake_messages.rs`: an incoming message now gives its `id` as well (`Incoming`), and `transaction_complete(id)` writes the reference's answer. `handshake.rs`: a message with the target `/streaming/sessionLifetimeManagement/serverInitiatedDisconnect` is answered on the message channel and reported by `Handshake::ended_by_console`. Tests: the parser gives the `id`; the answer's text; the disconnect answered with its `id` and reported; other targets, among them a dialog transaction, neither answered nor reported.
2. **Session.** `live_session.rs`: the loop ends with `Ending::ByService` and the line "The console ended the session." when the handshake reports it, so T96 does not reconnect.
3. **Tries.** `reconnect.rs`: the count is never reset within a session, as the owner chose; a try that loses its picture again uses one. `session_end.rs`: the picker's line says the client used its 3 tries. Tests: the tries used up by failed tries and by tries that drop again; a try that ends otherwise ends the session.
4. **Documents.** `docs/features.md` with a revision row; B12's entry.

## Deviations from the spec

None.

## Verification

- `cargo fmt --all --check` and `cargo clippy --workspace --all-targets --locked -- -D warnings` pass.
- `cargo test --workspace --locked`: 596 passed, 0 failed, 4 ignored (592 before).
- Unverified against the console: the owner's check, with T96's, is still to come.
