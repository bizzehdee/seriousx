# Friends: who is online and what they play

Task [#250](https://github.com/bizzehdee/seriousx/issues/250). Read-only requests sent on 2026-12-26 with the owner's sign-in and OK, by a temporary probe that printed field names, types and counts, and was removed.

## The question

The requests were known only from Microsoft's web client and from other projects, such as [`go-xsapi`](https://github.com/df-mc/go-xsapi/tree/cf40b6038db5c10d4c5da42206f5358643614019/social). Does this client's sign-in work for them, and does the list of friends say who is online?

## What the services answered

Both took the web token that the library uses, with no signature, and answered 200.

| Request | Contract | What it gives |
|---|---|---|
| `GET peoplehub.xboxlive.com/users/me/people/friends/decoration/presencedetail` | 7 | `people[]`: `gamertag`, `modernGamertag` with its suffix, `displayPicRaw`, `presenceState`, `presenceText`, `lastSeenDateTimeUtc`, and `presenceDetails[]` with `State`, `Device`, `TitleId`, `PresenceText`, `IsGame`, `IsPrimary` |
| `GET userpresence.xboxlive.com/users/me/groups/People?level=all` | 3 | `state`, and `lastSeen` with the device, the game and the time |

- The probe asked for the decorations `detail,preferredcolor,multiplayersummary` too. The client does without them, and the fields that it reads still come.
- The friends' list has the presence with it, so the second request adds nothing.
- `lastSeenDateTimeUtc` and `presenceDetails` are missing for some friends.
- `isFriend` is true at the top of an entry, and false in its `detail`: read the one at the top.
- The answer has much that the client does not need, among it real names, places and biographies.
- Pictures are on `images-eds-ssl.xboxlive.com`, over HTTPS.

## Decision

- One request, to `peoplehub`, once a minute while the tab shows.
- Read only the fields that the tab shows. Real names, biographies, places and linked accounts are not even parsed.
- Pictures at the size that the [game details](game-details.md) found the server to make. Pictures only from `images-eds-ssl.xboxlive.com`, over HTTPS, without a token, in memory only.

## Not settled

- **A friend who is online.** Nobody was at the time, so the values of `presenceState` and `State` for one, and where the game's name stands, were not seen. The owner's check of the tab has to show it, or the probe is run again.
- A friend who hides the presence, and an account without friends.
