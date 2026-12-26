# Xbox Cloud Gaming: the sign-in, the games and one stream

Task [#233](https://github.com/bizzehdee/seriousx/issues/233). The references were read on 2026-12-22, and both probes ran on 2026-12-26. No probe code is in the repository.

## The question

Can this client sign in to Xbox Cloud Gaming with the sign-in it has, read which games the account may play there, and stream one? Is the feature worth building?

## What the references show

From `greenlight` at `9b785660` and `xal-node` at `71d3ba1d`. A cloud session uses the requests of a console session, with a token of another offering, `xgpuweb` or `xgpuwebf2p` in place of `xhome`, the path `/v5/sessions/cloud/play`, and a game's `titleId` in place of the console's `serverId`.

## Probe 1: the token and the games

Run on Linux with the owner's sign-in. No session was started, so it used no playtime.

| Request | Result |
|---|---|
| `POST https://xgpuweb.gssv-play-prod.xboxlive.com/v2/login/user`, `offeringId` `xgpuweb`, with the XSTS token the client gets for a console | 200. `gsToken`, valid for 14400 s, and 19 regions, one of them the default. `xgpuwebf2p` was not needed, so it was not asked. |
| `GET /v2/titles` at the default region | 200, 1,255,402 bytes in 0.6 s: 2,933 games in one answer, with `continuationToken` null |
| `GET /v2/titles/mru?mr=25` | 200, the same form, and `titleHistory.lastTimePlayed` for each game |
| `POST https://catalog.gamepass.com/v3/products?…&hydration=RemoteHighSapphire0`, 100 product IDs, no token | 200, 966,191 bytes in 1.0 s: all 100 products |

What this means for the later tasks:

- **The list is every cloud game, not the account's.** `details.hasEntitlement` marks those the account may play, and only a small part is marked. `isFreeInStore` was false on every game.
- Every game has a `titleId`, `details.productId` and a numeric `details.xboxTitleId`. The product ID is what the library keeps for a console's games, so the two lists can be matched by it.
- **No answer of the list holds a name or art.** The catalogue has `ProductTitle`, and `Image_Tile` and `Image_Poster` with a `URL`; one product in the 100 had no `Image_Tile`.
- **The list is larger than the 1 MiB that the client reads of an answer** (`MAX_RESPONSE_BYTES`). It needs a limit of its own. A catalogue batch of 100 is close to the limit, so batches have to be smaller, or have a larger limit too.
- `supportedInputTypes` has `Controller` on all 2,933 games and `MKB` on 232, so most games take no keyboard and mouse.
- The time limit's field is `maxSessionLengthInSeconds`; the reference's type calls it `maxGameplayTimeInSeconds`. No answer named the playtime left in the month.

## Probe 2: one stream

Run on Linux on 2026-12-26 with the owner's agreement and choice of game, once, for 65 seconds of stream. It was the client's own session code, with the cloud's token, path and a `titleId`, and `serverId` empty.

| Step | Result |
|---|---|
| `GET /v1/waittime/<title ID>` | 200: `estimatedAllocationTimeInSeconds` 0, `estimatedProvisioningTimeInSeconds` 10, `estimatedTotalWaitTimeInSeconds` 10 |
| `POST /v5/sessions/cloud/play` | 202, with `sessionPath` and `queueConfig` |
| The states | `ReadyToConnect` after 0.1 s, `Provisioning` after 1.1 s once the MSAL token was sent, `Provisioned` after 9.0 s |
| SDP, ICE and the handshake | As with a console. Connected 1.2 s after `Provisioned`. |
| Video | H.264 Main, 1920 by 1080: 3,528 frames in 64.8 s, 54 a second on average, over still menus at 0.09 MB per second. No frame followed a gap. |
| Sound | 3,221 packets, with no gap |
| Controller | Both presses of A worked: the title screen gave way to the profile choice, and that to the game's menu |
| Rumble | None arrived, and nothing in the menus was known to cause any |
| `DELETE` of the session | Accepted |

- The messages are a console's, and `titleinfo` names the game. `/streaming/systemUi/messages/ShowGameTimeNotification` is a message the client does not know; it came four times, and its content was not read. It may tell the playtime.
- The service showed the game's own picture while the game loaded.
- Nothing in the client's connection, video, sound or input had to change.

## The limits and the terms

- **Playtime.** Microsoft [announced](https://news.xbox.com/en-us/2026/09/03/xbox-cloud-gaming-changes/) on 2026-09-03 a monthly limit from November 2026: 15 hours with Game Pass Ultimate, 10 with Premium and 5 with Essential, with more to buy.
- **Terms.** The [Microsoft Services Agreement](https://www.microsoft.com/en-us/servicesagreement), published 2026-07-30 and in effect from 2026-09-30, section 8.b.vii, read on 2026-12-26, does not allow a user to enable access to the services "by unauthorized third-party applications". This client is one, for a console's stream as much as for the cloud's. What Microsoft does about it is not known.

## Decision

On 2026-12-26 the owner, told of the terms and the limits, decided to go on. The library shows only the cloud games that the signed-in account may play. The tasks are #234 to #237.

## Not verified

- `WaitingForResources`, the state of the queue: there was no wait.
- The codes of the errors for no playtime and for a game that is not available. Causing them on purpose would use up the owner's playtime, so an unknown code is shown as it is.
- Rumble, the picture over a long session, and a game that needs another resolution.
- The sign-in on Windows, and an account that `xgpuweb` refuses.
- What `ShowGameTimeNotification` holds.
