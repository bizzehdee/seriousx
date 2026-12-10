# Where a title's name can come from

For T113. The console's `/streaming/properties/titleinfo` message gives `titleid` (eight hexadecimal digits) and `titleaumid` (an application ID, which can be empty), and no name ([the console's messages](../../docs/decisions/m3-console-messages.md)).

## The reference projects

- `xbox-xcloud-player` at `a6511a64`, `src/channel/message/handler.ts`: the case `/streaming/properties/titleinfo` does `console.log('Title update:', data)` and nothing else. No name is looked up.
- `greenlight` at `ed35a59d`, `packages/player/src/client/lib/channel/message/handler.ts`: the same handler, the same `console.log`. No name is looked up for a console session.
- `greenlight` at `ed35a59d`, `packages/desktop/main/helpers/titlemanager.ts`: names for its Cloud Gaming library, not for the running title. It posts batches of up to 100 product IDs to `https://catalog.gamepass.com/v3/products?market=US&language=en-US&hydration=RemoteHighSapphire0` with the headers `ms-cv: 0`, `calling-app-name: Xbox Cloud Gaming Web` and `calling-app-version: 21.0.0`, and no token. The products are keyed by store product ID, carry `XCloudTitleId`, `XboxTitleId` and `StoreId`, and come from the Cloud Gaming lists (`/sigls/v2?id=…`). A title ID alone does not find a product.
- `xcloud-rs` and `stratix`: a code search for `titleinfo` found nothing in `xcloud-rs`, and in `stratix` only its cloud library screens, not the message.

## Xbox Live's title service (TitleHub)

From `OpenXbox/xbox-webapi-python` at `672f34f2` (MIT), `xbox/webapi/api/provider/titlehub/__init__.py` and its test:

- Base `https://titlehub.xboxlive.com`. Headers: `x-xbl-contract-version: 2`, `Accept-Language: <locale>`, and `Authorization: XBL3.0 x=<user hash>;<XSTS token>` (`xbox/webapi/authentication/models.py`), with the token for the relying party `http://xboxlive.com`.
- By title ID: `GET /users/xuid(<xuid>)/titles/titleid(<title ID in decimal>)/decoration/<fields>`, fields joined by commas, for example `detail`.
- By package family name: `GET /users/xuid(<xuid>)/titles/pfn(<pfn>)/decoration/<fields>`.
- In a batch, without an XUID: `POST /titles/batch/decoration/<fields>` with `{"pfns": [<pfn>, …], "windowsPhoneProductIds": []}`.
- The answer is `{"titles": [ … ]}`; each title has `titleId` (decimal text), `pfn`, `name`, `type` and more. The recorded answer in `tests/data/responses/titlehub_titleinfo.json` has `titleId` `1717113201` and `serviceConfigId` ending `66591171`: 1717113201 is `66591171` in hexadecimal, so the console's `titleid` read as hexadecimal is TitleHub's title ID.
- An application ID is `<pfn>!<application>`; the recorded title's `pfn` is `Microsoft.SeaofThieves_8wekyb3d8bbwe`.

Not verified: that TitleHub answers with this client's token, for the dashboard and system applications, and in which language without a locale setting.
