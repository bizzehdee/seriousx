# T38: ICE exchange in `signalling`

## Source

- Phase document: [Phase 4](../tasks/task_phase_4.md).
- [The extract](../research/extracts/xbox-xcloud-player-transport.md#4-the-ice-exchange): `src/lib/stream.ts`, lines 178 to 208, `src/example/stream.ts`, lines 125 to 137, and `src/lib/ice.ts`, line 30, of `xbox-xcloud-player` at commit `a6511a645736f4988f77323284c6f0f36bf93aef`.
- [Protocol](../docs/protocol.md), step 6.

## Scope

In scope, in `crates/signalling`:

- `SignallingClient::exchange_ice`: send the client's candidates in the form of the reference, ask for the console's candidates at the reference's interval, and return them as `IceCandidate` values of `core`.
- The time limit and the wait of T37.
- A `NOTICE` entry for the ported request.
- `docs/architecture.md`: `signalling` depends on `core` for the candidate type.

Out of scope:

- Finding the client's candidates and applying the console's (T39). The extra candidates that the reference derives from a Teredo address belong to T39 too.

## Design

- **The request.** Each candidate is sent as a JSON text with `candidate`, `sdpMid`, `sdpMLineIndex` and `usernameFragment`. The body is `{ "candidates": [text, ...] }`.
- **The reply.** The exchange response is a JSON text: an array of objects with `candidate`, `sdpMid` and `sdpMLineIndex`.
- **The end marker.** The reference skips an entry whose candidate is `a=end-of-candidates`. It is not a candidate, so `signalling` leaves it out.
- **Tolerance.** `sdpMid` is read as a text or a number, because no recorded reply exists yet. Any other field is ignored.

## Security

- Candidates hold network addresses. They are never logged and never part of an error. The log gives their number only.
- Each candidate of the console is checked: a size limit and no control character. The list has a size limit.

## Done when

- Tests against a local server pass on Windows and Linux for: the body of the request, candidates after "not yet" replies, the end marker, the time limit, a rejected request, and a reply the client does not accept.
