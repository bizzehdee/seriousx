# The console says when it ends a session, before the connection closes

Established: 2026-12-11, from the log of the owner's T96 check (B12).

When the console is used in person or from another app during a session, it sends on the message channel a `TransactionStart` with the target `/streaming/sessionLifetimeManagement/serverInitiatedDisconnect`. About a second later the data channels close, and the connection then looks lost. While the console stays in use, a new session gets the same message about 2 seconds after its handshake.

- **Check the console's messages before blaming the network.** A closing that follows this message is the console's choice, not a network fault: it must not be reconnected.
- **The reference answers it** with a `TransactionComplete` carrying the message's `id`, then closes (`greenlight` at commit `ed35a59d`, `packages/player/src/client/lib/channel/message/handler.ts`, lines 17 to 20).

Read when a session ends as `ConnectionLost` with no network change, or when handling another of the console's messages.
