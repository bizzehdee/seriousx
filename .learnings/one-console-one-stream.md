# One console streams to one client at a time

Established: 2026-12-11, from the owner's Windows and Linux machines streaming from the same console, with the client at commit `604fe43`. Not confirmed in the reference sources.

When a second client starts a session on a console that is already streaming, the first client's connection ends: ICE reaches `Disconnected` a few seconds later, and the client reports "The connection to the console ended." No error or reason reaches the first client.

- **Two clients with reconnect fight for ever.** With T96's reconnect each client starts a new session after its drop, which takes the console from the other. Both looped about every 10 seconds (bugs B13 and B14).
- **It looks like a network fault.** The first client sees only the dropped connection. Before suspecting the transport or the network, check that no other client, on another machine or in another app, streams from the same console.

Read when a session drops a few seconds after connecting, or when changing reconnect.
