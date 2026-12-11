# One console streams to one client at a time

Established: 2026-12-11, from the owner's Windows and Linux machines streaming from the same console, with the client at commit `604fe43`. Not confirmed in the reference sources.

When a second client starts a session on a console that is already streaming, the first client's connection ends a few seconds later, and that client reports "The connection to the console ended."

- **Two clients with reconnect fight for ever.** With T96's reconnect as it was, each client started a new session after its drop, which took the console from the other. Both looped about every 10 seconds (bugs B13 and B14).
- **The console may say so first.** The console sends `serverInitiatedDisconnect` before it ends a session when it is used in person or from another app ([learning](console-ends-session-before-closing.md), B12). Whether it sends it when another Remote Play client takes it was not checked: the client of these runs did not log the message. A capture of the first client's messages (`record --capture`) during a takeover would settle it.
- **It looks like a network fault.** Before suspecting the transport or the network, check that no other client, on another machine or in another app, streams from the same console.

Read when a session drops a few seconds after connecting, or when changing reconnect.
