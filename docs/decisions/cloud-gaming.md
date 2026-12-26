# Xbox Cloud Gaming: the sign-in, the games and one stream

Task [#233](https://github.com/bizzehdee/seriousx/issues/233). The references were read on 2026-12-22, and the first probe ran on 2026-12-26. No probe code is in the repository.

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

Not run. It uses playtime, so it waits for the owner's agreement and choice of a game.

## The limits and the terms

- **Playtime.** Microsoft [announced](https://news.xbox.com/en-us/2026/09/03/xbox-cloud-gaming-changes/) on 2026-09-03 a monthly limit from November 2026: 15 hours with Game Pass Ultimate, 10 with Premium and 5 with Essential, with more to buy.
- **Terms.** The [Microsoft Services Agreement](https://www.microsoft.com/en-us/servicesagreement), published 2026-07-30 and in effect from 2026-09-30, section 8.b.vii, read on 2026-12-26, does not allow a user to enable access to the services "by unauthorized third-party applications". This client is one, for a console's stream as much as for the cloud's. What Microsoft does about it is not known.

## Decision

Open. The owner decides whether to go on after reading this record.

## Not verified

- That a cloud session starts, and that its video, sound, controller and rumble work with the client as it is.
- The states of the queue, and the codes of the errors for no playtime and for a game that is not available.
- The sign-in on Windows, and an account that `xgpuweb` refuses.
