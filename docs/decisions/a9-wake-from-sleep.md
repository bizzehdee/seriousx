# A9: waking a console from Sleep

Run by the owner on 2026-12-10, on Windows, with the `consoles` and `session` subcommands on the branch `feat/m2-signalling` (commit `ef1b87f`). The owner pasted the output of each run and described the console. This file holds no console name, no server ID and no token.

Assumption A9 in [Risks](../risks.md): "The client can wake a console that is in Sleep mode."

## What was run

1. `seriousx consoles`.
2. `seriousx session`, which starts a session, waits until it is ready and stops it.
3. `seriousx consoles` again.

The console is an Xbox Series X. The owner states that it was off, in Sleep, before the second run.

## What was observed

| Step | Observed |
|---|---|
| 1 | The console list gives the power state `ConnectedStandby`. |
| 2 | The session is ready 8.3 seconds after the start request, and is then stopped. |
| 3 | The console list gives the power state `On`. |

The owner saw no visible sign of the console turning on during step 2.

## Result

| Assumption | Result |
|---|---|
| A9 | **Holds** for a console in Sleep. The session start brought the console from `ConnectedStandby` to `On`, and the session was ready within 8.3 seconds. The fallback ("Document that the console must be on") is not needed for this mode. |

`ConnectedStandby` is taken to be what the service reports for Sleep: the owner's statement and the list agree. The power option on the console itself was not read.

## What this does not settle

- **A console set to "Shutdown (energy saving)".** Not tested. Such a console may not be reachable at all.
- **How much of the 8.3 seconds is the wake.** No run was made with the console already on.
- **Which request wakes the console.** The start request is the likely one; the output does not separate it from the state requests.
- **A wake from outside the home network.** The run was on the owner's network.
- **Other console models.** One Xbox Series X was used.

## Consequences

- The default wait of 60 seconds leaves room: this wake took 8.3 seconds.
- **The console stays on after the session is stopped.** Step 3 shows `On` after the stop request succeeded. The `session` subcommand therefore leaves a console that was asleep powered on. How long it stays on is not measured; the console's own idle setting decides it. The reference has no request that puts a console back to sleep.
