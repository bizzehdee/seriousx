# A session can go from `Provisioning` to `Provisioned` with no `ReadyToConnect`

Established: 2026-12-12, from the owner's `seriousx record --capture` run against their Xbox Series X (#29).

The reference (`xbox-xcloud-player`, see [the session requests extract](../research/extracts/xbox-xcloud-player-session-requests.md)) and [the M2 reference revision](../docs/decisions/m2-reference-revision.md) give the order `Provisioning`, `ReadyToConnect` (send the MSAL token), `Provisioned`. In this run the service answered `Provisioning` to ten state polls, one a second, and then `Provisioned`. It never answered `ReadyToConnect`, so the client requested no MSAL token and sent none, and the session connected.

Why is not known. Two candidates, neither checked: the state lasted less than the one-second poll interval, or the console did not need the user logged in again. The client already treats `Provisioned` as ready whether or not a token was sent (`crates/signalling/src/wait.rs`).

So a capture of one session start may hold no MSAL token reply and no MSAL delivery reply; the hand-written ones in the tests stay until a run passes through `ReadyToConnect`.
