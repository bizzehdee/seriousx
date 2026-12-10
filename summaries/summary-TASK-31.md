# T31: Acceptance run

## Spec

[spec-TASK-31](../specs/spec-TASK-31.md)

## Work carried out

The owner ran `seriousx consoles`, then `seriousx session`, then `seriousx consoles` again, on 2026-12-10 on Windows, with the stored sign-in. The branch `feat/m2-signalling` was at commit `ef1b87f`; the terminal could not be read, so the commit of the first two runs is taken from the branch and not from their output. The owner pasted the output of each run.

## Observations

| Run | Observed |
|---|---|
| `consoles` | One console, with a name, a server ID, the type `XboxSeriesX` and the power state `ConnectedStandby`. |
| `session` | "Starting a session on" the console, "Waiting up to 60 seconds", "The session was ready after 8.3 seconds", "The session is stopped". |
| `consoles`, after the session | The same console, with the power state `On`. |

The phase's "Done when" holds on Windows: the command-line tool lists the owner's console and reports a ready session.

## What this settles

Each item was listed as unverified in the summary of its task.

- **Console list (T23).** The real service accepts the request with the streaming token on the address of the default region, and with the headers of the reference. Its response has the four fields the client reads, and their values pass the checks. The server ID has the form of the reference's example: 16 characters, digits and capital letters.
- **Session start (T24).** The service accepts the "play" request with the body of the reference, and the session path it returns passes the path check.
- **Session state (T25).** The state reaches `Provisioned`, which the client reads as ready, 8.3 seconds after the start request.
- **Stop (T28).** The service answers the delete request with a success status.
- **Power states.** Two values are now seen: `ConnectedStandby` and `On`.

## What this does not settle

- **The MSAL token delivery (T26).** The output does not say whether the session asked for the token. In the reference a session becomes ready only after the token is sent, so the delivery probably ran, and with it the MSAL token request. Neither is observed.
- **The states between the start and `Provisioned`.** The subcommand prints only the result.
- **A failed session and the shape of its details, the time limit, and HTTP 401** against the real service. None occurred.
- **Which headers and which settings of the body the service needs.** Every value of the reference was sent.
- **A second console, or a name with characters outside ASCII.** The account has one console.
- **Linux.** The runs were on Windows.

## Deviations from the spec

None.

## Follow-up

- The `session` subcommand cannot show the states it passes through. A way to see them would settle the first two open points. The log lines exist, and no log subscriber is installed; a dependency for one needs the owner's approval.
- The console stayed on after the session was stopped. See [the A9 record](../docs/decisions/a9-wake-from-sleep.md).
