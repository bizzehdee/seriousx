# T37: SDP exchange in `signalling`

## Source

- Phase document: [Phase 4](../tasks/task_phase_4.md).
- [The extract](../research/extracts/xbox-xcloud-player-transport.md#3-the-sdp-exchange): `src/lib/stream.ts`, lines 80 to 136 and 162 to 176, and `src/example/stream.ts`, line 123, of `xbox-xcloud-player` at commit `a6511a645736f4988f77323284c6f0f36bf93aef`.
- [Protocol](../docs/protocol.md), step 5.

## Scope

In scope, in `crates/signalling`:

- `SignallingClient::exchange_sdp`: send the offer with the body of the reference, ask for the answer at the reference's interval, and return the SDP answer.
- A time limit, which the reference does not have. The caller passes it.
- The wait for an exchange response as its own function, because the ICE exchange of T38 waits in the same way.
- A `NOTICE` entry for the ported request.

Out of scope:

- Writing the offer (T36). Reading the answer (T39). The second offer that the reference sends for the microphone.

## Security

- The offer and the answer hold ICE passwords, certificate fingerprints and network addresses. Neither is written to a log or to an error.
- The answer is checked before it is returned: a size limit, and no control character other than a line end.

## Differences from the reference

- The reference waits without a limit. The client stops after the time limit.
- The reference tries again when a request for the answer fails. The client reports the failure, as every other request does. An HTTP 401 is still answered with one token refresh.

## Done when

- Tests against a local server pass on Windows and Linux for: the body of the offer request, an answer after "not yet" replies, the time limit, a rejected offer, a reply the client does not accept, and an HTTP 401.
