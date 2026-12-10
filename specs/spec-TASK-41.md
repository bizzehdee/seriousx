# T41: Keepalive requests

## Source

- Phase document: [Phase 4](../tasks/task_phase_4.md).
- [The extract](../research/extracts/xbox-xcloud-player-transport.md#6-keepalive): `src/lib/stream.ts`, lines 211 to 219, `src/example/stream.ts`, lines 66 to 76, and `post` in `src/apiclient.ts`, lines 115 to 141, of `xbox-xcloud-player` at commit `a6511a645736f4988f77323284c6f0f36bf93aef`.
- [Protocol](../docs/protocol.md), step 9.

## Scope

In scope, in `crates/signalling`:

- `SignallingClient::send_keepalive`: one keepalive request for a session, and what its reply says about the session.
- The interval of the reference, 30 seconds, as a public constant.
- A `NOTICE` entry for the ported request.

Out of scope:

- The timer that sends the request every 30 seconds. It belongs to the loop that runs a stream (T43), which also owns the other timers.

## Design

- **The request.** `POST <sessionPath>/keepalive` with an empty body.
- **The reply.** The reference reads the JSON body whatever the status is, and stops when its `code` is `SessionNotActive` or `SessionNotFound`. The client does the same and reports "the session has ended" for those two codes. Any other reply with a success status means "the session is active". Any other status is an error.

## Done when

- Tests against a local server pass on Windows and Linux for: the request, a reply for an active session with and without a body, each of the two codes, and a failure status without one of the codes.
