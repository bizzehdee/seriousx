# T24: Session start

## Source

- Phase document: [Phase 3](../tasks/task_phase_3.md).
- [Protocol](../docs/protocol.md), step 2. Request details: [Session requests](../research/extracts/xbox-xcloud-player-session-requests.md), section "2. Session start".

## Scope

In scope:

- The "play" request for a console from the console list, with the body of the reference.
- A `Session` that holds the checked path of the session, for the requests of T25 and T26.

Out of scope:

- Waiting for the session (T25), the MSAL token (T26), stopping the session (with T28).
- A setting for the locale. The body sends `en-US`, the default of the reference.

## Security

- The service returns the path that every later request uses. The client checks it before use: segments of letters, digits, `-` and `_`, separated by `/`, and at most 256 bytes. A path with `..`, `//`, `?`, `#`, `%`, `@`, `:` or `\` is rejected, so a response cannot direct a token-carrying request anywhere but under the same host.

## Units of work

1. **Client.** A POST request with a JSON body, with one content type header.
2. **Session path.** The checked `SessionPath`.
3. **Session start.** `SignallingClient::start_session(&Console)` returning a `Session`.
4. **Records.** `NOTICE` entry.

## Tests

Against a local server, with made-up values:

- The request has the body of the reference with the server ID of the console, the token and one content type.
- The session path of the response is kept; a path that is not accepted is rejected.
- HTTP 401 once: refresh and send again. Another status is an error.
- Unit tests of the path check.

## Done when

- The tests pass on Windows and on Linux, with `fmt` and `clippy` clean.
