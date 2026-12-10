# T28: Subcommand that starts a session

## Source

- Phase document: [Phase 3](../tasks/task_phase_3.md).
- [Features](../docs/features.md): "Command-line tool". Owner's decision of 2026-12-10: the wait is 60 seconds by default and can be changed.
- Stop request: `stop` in `src/lib/stream.ts` of the reference (`DELETE /<sessionPath>`).

## Scope

In scope:

- `seriousx session`: uses the stored sign-in, chooses a console, starts a session (T24), waits until it is ready (T25, T26), reports the time that took, and stops the session.
- `--console <NAME_OR_ID>`: the console, by its name or its server ID as `consoles` prints them. Not needed when the account has one console.
- `--timeout <SECONDS>`: the wait, 60 by default, 1 to 3600.
- `--config <PATH>`, as `sign-in` has.
- The stop request in `signalling`.

Out of scope:

- The SDP and ICE exchange and the keepalive (phase 4). The subcommand ends at a ready session.

## Decision: the subcommand stops the session

The task text says "starts a session on a console and reports when the session is ready". The subcommand also stops the session before it ends, on success and on failure. Nothing uses the session in this phase, and a session left open keeps the console in a streaming session that no client attends. The owner can reverse this.

## Console choice

| `--console` | Consoles on the account | Result |
|---|---|---|
| not given | one | That console. |
| not given | none | Error. |
| not given | several | Error that asks for `--console`. |
| given | one has that server ID | That console. |
| given | exactly one has that name | That console. |
| given | several have that name | Error that asks for the server ID. |
| given | no match | Error that names `seriousx consoles`. |

## Output

```
Starting a session on Living room.
Waiting up to 60 seconds for the session to be ready.
The session was ready after 12.5 seconds.
The session is stopped.
```

## Tests

Against a local server, with a clock that only a sleep moves: the output of a ready session and the stop request; each row of the console choice; a failed session and a session over the time limit are errors, and the session is stopped; a stop that fails; no token in the output. In `signalling`: the stop request, HTTP 401 once, another status. The command line parses the options and their limits.

## Done when

- The tests pass on Windows and on Linux, with `fmt` and `clippy` clean.
- `seriousx session --help` describes the subcommand.
