# Details of a game: when it was played, for how long, and its achievements

Task [#249](https://github.com/bizzehdee/seriousx/issues/249). Read-only requests sent on 2026-12-26 with the owner's sign-in and OK, by a temporary probe that printed field names, types and counts, and was removed.

## The question

The requests were known only from other projects' code: [`xbox-webapi-python`](https://github.com/OpenXbox/xbox-webapi-python/tree/672f34f256f18640d387147867950234fc2e140f/xbox/webapi/api/provider) and [StreamCloud](https://github.com/RepGraphics/streamcloud/tree/12e0dcc9e9d908fd53f96dfc732d409f84f679b1/packages/platform/src/controller). Does this client's sign-in work for them, and what do they answer?

## What the services answered

Every request took the web token that the library uses, with no signature, and answered 200.

| Request | Contract | What it gives |
|---|---|---|
| `GET titlehub.xboxlive.com/users/xuid({me})/titles/titleid({id})/decoration/achievement,image,scid` | 2 | One game, about 4 KB: `titleHistory.lastTimePlayed`, `images`, and in `achievement` the sums `currentAchievements`, `currentGamerscore`, `totalGamerscore`, `progressPercentage`, `sourceVersion` |
| `GET …/titles/titlehistory/decoration/achievement,image,scid` | 2 | The same for every game ever played |
| `POST userstats.xboxlive.com/batch`, `MinutesPlayed` | 2 | `statlistscollection[].stats[].value`, whole minutes as text; the `value` is absent for some games |
| `GET achievements.xboxlive.com/users/xuid({me})/achievements?titleId={id}&maxItems=50` | 2 | Xbox One and Series: pages of 50 with `pagingInfo.continuationToken` and `totalRecords` |
| The same | 1 | Xbox 360: the achievements earned, with their dates |
| `GET …/titleachievements?titleId={id}&maxItems=50` | 1 | Xbox 360: every achievement, in pages |

- **Title ID.** The number that the console gives for an installed game is the one that these services take. For a cloud game it is `XboxTitleId` in the Game Pass catalogue's answer, which the client already asks for: every cloud game had one, and for each installed game it was equal to the console's.
- **Never played.** An installed game can be missing from the history.
- **The number of achievements.** `totalAchievements` is 0 for many games that have some. `totalRecords` of the list is the number.
- **Progress.** `progressState` is `Achieved`, `InProgress` or `NotStarted`; `progression.requirements[]` has `current` and `target` for some achievements only. One not unlocked has the date `0001-01-01`.
- **Secret ones.** A locked secret achievement comes with its real name and description, so the client has to hide them.
- **Xbox 360.** `unlocked` is false for all in the full list, earned or not: only the list of those earned says which, joined by `id`. There is an `imageId` and no address of a picture.
- **Pictures.** An achievement's icon is on `images-eds-ssl.xboxlive.com`, over HTTPS, not on the host of the library's art.

## Decision

- Ask for one game at a time, never for the history: with a few hundred games it is about 1 MB, which is the HTTP layer's limit.
- Keep the catalogue's `XboxTitleId` with a cloud game's details (#247).
- Show the number of achievements from the list, and leave out the time played when it has no value.
- Xbox 360: two lists, joined; no pictures.
- Icons: only from `images-eds-ssl.xboxlive.com`, over HTTPS, without a token.

## Not settled

- What the services answer when an account's privacy settings are stricter.
- The size and format of the icons, and whether a smaller one can be asked for.
- The limits on requests: none was met.
