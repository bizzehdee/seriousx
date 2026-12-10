# T26: MSAL token delivery

## Source

- Phase document: [Phase 3](../tasks/task_phase_3.md).
- [Protocol](../docs/protocol.md), step 3. Request details: [Session requests](../research/extracts/xbox-xcloud-player-session-requests.md), section "4. MSAL token delivery".
- [Authentication](../docs/authentication.md): the MSAL token is requested immediately before use and is not kept.

## Scope

In scope:

- When the wait of T25 sees the state `ReadyToConnect`, the client requests an MSAL token from `TokenManager` and sends it to the session with the "connect" request. It then continues to wait.
- The token is sent one time for each wait, also when the state stays `ReadyToConnect` for several polls.

Out of scope:

- Sending the token a second time when the session stays in `ReadyToConnect`. The reference sends it once for each change into the state.

## Security

- The MSAL token is requested only when the session asks for it, and goes only to the session path on the `https` address of the region. It is held for the one request and appears in no log and no error.

## Units of work

1. **`auth`.** `Reply::require_success` for a response whose body is not read.
2. **Delivery.** `send_msal_token` in its own module of `signalling`.
3. **Wait.** The state `ReadyToConnect` in `wait_until_ready`.
4. **Records.** `NOTICE` entry.

## Tests

Against a local server, with made-up values: the token is sent once, with the body of the reference, and the session then becomes ready; no MSAL token is requested when the state never asks; a failed MSAL request and a failed "connect" request end the wait with their error; HTTP 401 on "connect" once; the time limit in `ReadyToConnect`.

## Done when

- The tests pass on Windows and on Linux, with `fmt` and `clippy` clean.
