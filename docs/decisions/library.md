# My library: the console's games, their art, and launching one

Task [#212](https://github.com/bizzehdee/seriousx/issues/212). Desk research on 2026-12-20, from the source of open-source projects read at fixed commits (listed in [the research index](../../research/index.md)), none of it kept in the repository, and one request for a public image. No request had been sent to Xbox Live's console command service or to TitleHub for this when this was written: the owner's check settles it.

## The question

The owner asked for a "My library" section: the client lists the user's games, and the user picks one to start a session that launches it. Two parts were unverified: where the list comes from, and whether a title can be started on the console from the client. The owner then asked for a grid with cover art.

## What the sources show

| Fact | Value | Sources |
|---|---|---|
| Installed list | `GET https://xccs.xboxlive.com/lists/installedApps?deviceId=<console ID>`, with the console command service's headers (`x-xbl-contract-version: 4`, `skillplatform: RemoteManagement`, the web token) | `xbox-webapi-python`, `xbox-webapi-node`, `homebridge-xbox-tv` |
| Its answer | `{"status": {"errorCode", "errorMessage"}, "result": [ … ], "agentUserId"}`; each entry has `oneStoreProductId` (can be null), `titleId` (a number), `aumid` (can be null), `name` (can be null), `isGame`, `contentType` ("Game", "App"), `lastActiveTime` (can be null), and install details | `xbox-webapi-python` model and recorded answer; `homebridge-xbox-tv` keeps the entries with a `name` and an `aumid` |
| Launch | `POST https://xccs.xboxlive.com/commands`, `type` "Shell", `command` "ActivateApplicationWithOneStoreProductId", `parameters` `[{"oneStoreProductId": <ID>}]`, the rest of the body as for turning the console off ([record](console-power.md)) | `xbox-webapi-python`, `homebridge-xbox-tv` |
| Console ID | The streaming service's server ID, as for turning the console off | [Turning the console off](console-power.md) |
| Art | TitleHub's `image` decoration: each title has `displayImage` and `images`, a list of `{url, type}` with types such as `BoxArt`, `Poster`, `Tile`, `Logo`, `SuperHeroArt`; the URLs are on `store-images.s-microsoft.com`, written with `http://` | `xbox-webapi-python` model and recorded answer |
| TitleHub batch | `POST https://titlehub.xboxlive.com/titles/batch/decoration/<fields>` with `{"pfns": [ … ], "windowsPhoneProductIds": []}`, no XUID | `xbox-webapi-python` ([title names](../../research/extracts/title-name-sources.md)) |
| Image format | One request on 2026-12-20 for the recorded answer's public `BoxArt` URL: with no query, a JPEG of 272 KB; with `?w=300&h=300`, a 300×300 JPEG of 19 KB; with `?w=300&h=300&format=png`, a 300×300 PNG, 8-bit RGBA, of 40 KB. The `http://` form answered HTTP 500 | The request, sent with no token and nothing about the user |

### Where the sources differ

- `homebridge-xbox-tv` keeps apps as well as games, and drops entries with no `aumid`; `xbox-webapi-python` keeps all.
- `parameters` and `sessionId` differ as for turning the console off; the client keeps the choice made there.

## Decision

- **List:** ask the console command service for the installed list each time the library is opened or its console changes. Keep entries whose `contentType` is "Game" or whose `isGame` is true (the owner's account gave no `isGame`: see below), a `oneStoreProductId` of 1 to 32 ASCII letters and digits, and a non-empty `name` (cut to 100 characters). Order by `lastActiveTime`, newest first; entries without one go last.
- **On disk:** as the owner decided, keep the list in `library.json` in the client's state folder, so the grid shows at once, and a "Clear library" setting that deletes it with the art. The art is kept in the same folder (`art/`), not a cache folder: it says which games the user has, so it gets the state folder's protection (0700 on Unix).
- **Art:** ask TitleHub for the `image` decoration of the games' package family names (the `aumid` before `!`), in batches of up to 100. Take the first `BoxArt`, else `Poster`, else `Tile`, else `displayImage`. Fetch it only when the host is exactly `store-images.s-microsoft.com` and the path starts `/image/`, always with `https`, with the query replaced by `w=300&h=300&format=png`, with no token, under the HTTP layer's 1 MiB limit and with no redirects. Decode with `png`, already a dependency, and refuse a picture larger than 1024 pixels on a side.
- **Launch:** send the Shell command once the session is connected, so the console is awake and the stream shows the game start. A refused launch is said in a notice; the session goes on.
- **Errors:** read `status.errorCode` as for turning the console off, with the same kinds.
- Nothing of a request, an answer, the list or the art is logged beyond the outcome's kind: they say what the user plays.

## What the owner's account showed

On 2026-12-21 the list came back on the owner's account with this client's token, and the library showed no games ([#222](https://github.com/bizzehdee/seriousx/issues/222)). A probe that printed only the answer's shape found 33 entries, all of which read, and none with an `isGame` field. `contentType` named each one: 14 "Game", 7 "App" and 12 "Dlc". The 12 add-ons had a `parentId` and no `titleId` or `aumid`. All 14 games had a valid product ID, a title ID, a name and an `aumid`, and 13 had a `lastActiveTime`. TitleHub gave art for 8 of the 14 games, the same 8 on a second try.

## A second source of art

The title service gives no art for 6 of the owner's 14 games ([#240](https://github.com/bizzehdee/seriousx/issues/240)). On 2026-12-22 Microsoft's public store catalogue, `GET https://displaycatalog.mp.microsoft.com/v7.0/products?bigIds=<product IDs>&market=US&languages=en-US`, had box art for all 6, on the same image server, and each picture passed the client's rules. With `fieldsTemplate=Browse` an answer was 4 to 24 KB for each product in place of 42 to 112 KB. So the client asks it, 20 products at a time, for the games still without art: `BoxArt`, else `Poster`, else `Tile`. The request has no token. The catalogue sees the product IDs and the network address, as the image server already does from the pictures. Microsoft does not document this use; a failure leaves the tile with the game's initials, as before.

## Not verified

- That the console command service accepts the launch with this client's token, on the owner's account.
- Why TitleHub gives no art for 6 of the owner's 14 games.
- Whether a launch while another game runs asks the user first on the console.
- That the image server keeps answering `format=png`.
- Rate limits: no source names one.
