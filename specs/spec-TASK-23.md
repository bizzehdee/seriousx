# T23: Console list

## Source

- Phase document: [Phase 3](../tasks/task_phase_3.md).
- [Protocol](../docs/protocol.md), step 1. Request details: [Session requests](../research/extracts/xbox-xcloud-player-session-requests.md), sections "Host and token", "Headers of every request" and "1. Console list".
- Owner's decisions of 2026-12-10: `signalling` depends on `auth` and uses its HTTP exchange and `TokenManager`; the logic of `xbox-xcloud-player` is ported, with the licence cited from `package.json`.

## Scope

In scope:

- `auth` makes its HTTP exchange (`Http`, `Reply`) and its base URL check public, and gains a GET request.
- `signalling` gets a client that sends a request with the streaming token to the default region, with the headers of the reference, and applies the HTTP 401 rule through `TokenManager`.
- The console list request, and a validated `Console` type.

Out of scope:

- The session requests (T24 to T26) and the subcommand (T27).
- A second page of the list. The reference does not request one; the client reports that more consoles exist.

## Security and privacy

- The streaming token is sent only to the `https` address of the default region. A test replaces the address, under the same rule as `Endpoints`: `https`, or `http` on a loopback address.
- Every text of the response is checked before use: length, and no control character, because a console name is printed to a terminal.
- The client reads only the fields it uses: name, server ID, console type and power state.
- No log line holds a console name, a server ID or a token.

## Units of work

1. **`auth`.** Public `Http` (with `get`), `Reply` and `checked_base_url`.
2. **Client.** `SignallingClient`: the request headers, the address from the default region, the 401 rule.
3. **Console list.** `SignallingClient::consoles` returning `ConsoleList`.
4. **Records.** `NOTICE` entry, the dependency of `signalling` on `auth` in [Architecture](../docs/architecture.md).

## Tests

Against a local server, with made-up values:

- A list is returned with its fields; the request carries the token and the headers of the reference.
- An empty list; a list that the service marks as incomplete.
- A name with a control character, and an over-long server ID, are rejected.
- HTTP 401 once: the tokens are refreshed and the request is sent again. HTTP 401 twice: the sign-in is forgotten.
- Another status is an error.
- No default region is an error; with one, the address is the region's.

## Done when

- The tests pass on Windows and on Linux, with `fmt` and `clippy` clean.
