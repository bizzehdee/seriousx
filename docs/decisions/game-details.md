# Details of a game: when it was played, for how long, and its achievements

Task [#249](https://github.com/bizzehdee/seriousx/issues/249). Read-only requests sent on 2026-12-26 with the owner's sign-in and OK, by a temporary probe that printed field names, types and counts, and was removed.

## The question

The requests were known only from other projects' code: [`xbox-webapi-python`](https://github.com/OpenXbox/xbox-webapi-python/tree/672f34f256f18640d387147867950234fc2e140f/xbox/webapi/api/provider) and [StreamCloud](https://github.com/RepGraphics/streamcloud/tree/12e0dcc9e9d908fd53f96dfc732d409f84f679b1/packages/platform/src/controller). Does this client's sign-in work for them, and what do they answer?

## What the services answered

Every request took the web token that the library uses, with no signature, and answered 200.

| Request | Contract | What it gives |
|---|---|---|
| `GET titlehub.xboxlive.com/users/xuid({me})/titles/titleid({id})/decoration/achievement,titlehistory` | 2 | One game, about 1 KB: `titleHistory.lastTimePlayed`, and in `achievement` the sums `currentAchievements`, `currentGamerscore`, `totalGamerscore`, `progressPercentage`, `sourceVersion` |
| `GET …/titles/titlehistory/decoration/achievement,image,scid` | 2 | The same for every game ever played |
| `POST userstats.xboxlive.com/batch`, `MinutesPlayed` | 2 | `statlistscollection[].stats[].value`, whole minutes as text; the `value` is absent for some games |
| `GET achievements.xboxlive.com/users/xuid({me})/achievements?titleId={id}&maxItems=50` | 2 | Xbox One and Series: pages of 50 with `pagingInfo.continuationToken` and `totalRecords` |
| The same | 1 | Xbox 360: the achievements earned, with their dates |
| `GET …/titleachievements?titleId={id}&maxItems=50` | 1 | Xbox 360: every achievement, in pages |

- **Last played.** For one game, `titleHistory` comes only when the decoration `titlehistory` is asked for; the history of every game has it always.
- **Title ID.** The number that the console gives for an installed game is the one that these services take. For a cloud game it is `XboxTitleId` in the Game Pass catalogue's answer, which the client already asks for: every cloud game had one, and for each installed game it was equal to the console's.
- **Never played.** An installed game can be missing from the history.
- **The number of achievements.** `totalAchievements` is 0 for many games that have some. `totalRecords` of the list is the number.
- **Progress.** `progressState` is `Achieved`, `InProgress` or `NotStarted`; `progression.requirements[]` has `current` and `target` for some achievements only. One not unlocked has the date `0001-01-01`.
- **Secret ones.** A locked secret achievement comes with its real name and description, so the client has to hide them.
- **Xbox 360.** `unlocked` is false for all in the full list, earned or not: only the list of those earned says which, joined by `id`. There is an `imageId` and no address of a picture.
- **Pictures.** An achievement's icon is on `images-eds-ssl.xboxlive.com`, over HTTPS, not on the host of the library's art. It is a PNG of 1920 by 1080 pixels, of up to 4 MB. With `&w=208&h=208` it comes as a PNG of 208 by 117, about 30 KB. The server makes some sizes only (64, 100, 128, 150, 200, 208, 300 and 424 square worked; 80, 96 and 177 gave 400), and refuses `format=png` with a size.

- **Many games at once** (#259, tried on 2026-12-26 in the same way). `GET …/titles/titlehistory/decoration/titlehistory` gives `lastTimePlayed` for every game ever played, at about 720 bytes each, without the achievements and pictures. The statistics service takes many entries in `stats`, and each in its answer has its `titleid`: 50 games took 3.5 seconds and all were answered; with 100 some were left out.

## Decision

- For a game's page, ask for one game at a time, never for the history: with the achievements of a few hundred games it is about 1 MB, which is the HTTP layer's limit.
- For the library's order, ask for the history with the decoration `titlehistory` alone, read up to 8 MB, and for the minutes 50 games at a time, only of games played since they were last asked for (#259).
- Keep the catalogue's `XboxTitleId` with a cloud game's details (#247).
- Show the number of achievements from the list, and leave out the time played when it has no value.
- Xbox 360: two lists, joined; no pictures.
- Icons: only from `images-eds-ssl.xboxlive.com`, over HTTPS, without a token, at `w=208&h=208`.

## Not settled

- What the services answer when an account's privacy settings are stricter.
- The limits on requests: none was met.
