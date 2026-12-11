# M7: Where the name of the running title comes from

Task T113 in [Phase 8](https://github.com/bizzehdee/seriousx/milestone/8). Checked on 2026-12-10 by reading source code; no request was made to any service. The sources are archived and indexed in [`research/`](../../research/index.md), with [an extract](../../research/extracts/title-name-sources.md).

## The question

The console's `/streaming/properties/titleinfo` message carries `titleid`, eight hexadecimal digits, and `titleaumid`, an application ID that can be empty ([the console's messages](m3-console-messages.md#2-streamingpropertiestitleinfo)). It carries no name. T114 puts the name in the window title. Where do the reference projects get it?

## What the references do

**None of them names the running title.** `xbox-xcloud-player` (`a6511a64`) and `greenlight` (`ed35a59d`) handle the message with one `console.log` and nothing else. `greenlight` names titles only in its Cloud Gaming library, from the Game Pass catalog, by store product ID. `xcloud-rs` does not handle the message, and `stratix` uses titles only in its cloud library.

## Ways to get a name

| | A. TitleHub by title ID | B. TitleHub by package name | C. Game Pass catalog | D. No request |
|---|---|---|---|---|
| Request | `GET https://titlehub.xboxlive.com/users/xuid(<xuid>)/titles/titleid(<id>)/decoration/detail` | `POST https://titlehub.xboxlive.com/titles/batch/decoration/detail` with the package family name | `POST https://catalog.gamepass.com/v3/products` with product IDs | None |
| Token | The web token the client already gets (XSTS, `http://xboxlive.com`) | The same | None | None |
| Input | `titleid`, as decimal; the user's XUID | `titleaumid` up to the `!` | A store product ID, which the message does not carry | `titleid` and `titleaumid` |
| Covers | Any title Xbox Live knows, taken to include apps and the dashboard (not verified) | Only messages whose `titleaumid` is not empty | Only Game Pass titles, and needs the catalog lists first | Every title, with no proper name |
| Sends to Microsoft | The title ID and the XUID, to Xbox Live, which already sees what the console runs | The package name | Product IDs | Nothing |
| New for the client | A new host and request; the XUID must be read from the web token's claims, which the client does not keep today | A new host and request | A new host, and lists that change | Nothing |
| Source | `xbox-webapi-python` `get_title_info` | `xbox-webapi-python` `get_titles_batch` | `greenlight` `titlemanager.ts` | — |

D's name is the package name of `titleaumid`, for example `Microsoft.SeaofThieves_8wekyb3d8bbwe` gives "SeaofThieves": readable for some titles, not for others, and nothing when `titleaumid` is empty, when only the title ID could be shown.

Unverified for A and B: that TitleHub answers this client's token; what it gives for the dashboard and system apps; and the language of the name, which follows `Accept-Language`.

## Recommendation

A, with B when the message has a package name and A fails, and the title ID while the answer is awaited or when both fail. One request per title change, its answer kept for the run. The token is sent only to `titlehub.xboxlive.com` over HTTPS, and neither the XUID, the title, nor its name goes into the log, since they describe what the user plays.

## Decision

The owner, 2026-12-10: TitleHub, as recommended. T114 calls TitleHub by title ID (A), with the request by package name (B) when A fails and the message has a package name, and shows the title ID while the answer is awaited or when both fail. T114 reads the XUID from the web token's claims, keeps it in memory only, and logs none of the XUID, the title or its name. Whether TitleHub answers this client's token is checked when T114 first runs it.
