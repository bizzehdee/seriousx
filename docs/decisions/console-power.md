# Turning the console off from the client

Task [#211](https://github.com/bizzehdee/seriousx/issues/211). Desk research on 2026-12-20, from the source of six open-source projects read at fixed commits (listed in [the research index](../../research/index.md)); none of it is kept in the repository. No request had been sent to the real service when this was written: the owner's check settles it.

## The question

The owner asked for the client to turn the console off, or put it to sleep, from the console picker, and for a setting that does it when a session ends. The project had not used Xbox Live's console command service before.

## What the sources show

| Fact | Value | Sources |
|---|---|---|
| Request | `POST https://xccs.xboxlive.com/commands` | all six |
| Headers | `Authorization: XBL3.0 x=<user hash>;<token>`, `x-xbl-contract-version: 4`, `skillplatform: RemoteManagement`, `Content-Type: application/json` | all that send it |
| Body | `destination` "Xbox", `type` "Power", `command` "TurnOff", `sessionId` a UUID, `sourceId` "com.microsoft.smartglass", `parameters`, `linkedXboxId` the console's ID | `xbox-webapi-python`, `xbox-webapi-node`, `homebridge-xbox-tv`, XStreamingDesktop |
| Answer | `status` with `errorCode` (`OK`, `CurrentConsoleNotFound`, `RemoteManagementDisabled`, `XboxDataNotFound`, `XboxNotPaired`) and `errorMessage`; `opId`; `destination` with the console's state | `xbox-webapi-python` models and test data; `xcloud-rs` |
| Token | XSTS for the relying party `http://xboxlive.com`: the client's web token, which TitleHub already uses | `xbox-webapi-python`, `xal-node`, `homebridge-xbox-tv`, XStreamingDesktop |
| Console ID | XStreamingDesktop copies the command service's console ID into the `serverId` it streams with, so it is the ID the streaming service lists | XStreamingDesktop `main/ipc/consoles.ts` |
| Sleep | No separate command: Power has only `WakeUp`, `TurnOff` and `Reboot` | all; `xcloud-rs` wraps about 50 commands |
| Precondition | The console's remote features on; `homebridge-xbox-tv` refuses to send while `remoteManagementEnabled` is false | `homebridge-xbox-tv` |

### Where the sources differ

- `parameters`: `[{}]` in `xbox-webapi-python`, `[]` in three others, `null` in `xcloud-rs`.
- `sessionId`: one UUID per client in two, a new one per command in two, a time-based one in one.
- `xcloud-rs` appears to write `commandType` for `type`, as its serde `alias` only applies to reading; no other source does.

## Decision

- Send the request as the majority does: `parameters` `[]` and a new UUID v4 as `sessionId` for each command. No signature and none of the extra client headers that two sources add.
- Use the streaming service's server ID as `linkedXboxId`, with no second console list.
- Treat any `errorCode` other than `OK`, and any status other than success, as not turned off, and say why in the picker.
- Do not wait on `/opStatus`: the picker lists the consoles again, which shows the new power state.
- Offer one action, "Turn off". What the console does then is unverified: the sources do not say, and it most likely follows the console's own power mode (standby with "Sleep", off with "Energy saving"). The documents say so.
- Nothing of the request or its answer is logged beyond the outcome's kind: they name the console and the user.

## Seen on the owner's console

On 2026-12-23 and 2026-12-24 ([#228](https://github.com/bizzehdee/seriousx/issues/228)):

- The service accepts the request as sent, and the console goes to `ConnectedStandby`. Its power mode was not read.
- The service goes on reporting `On` after that: for more than 15 s in one try, and for some minutes in another. The exact time was not measured. The picker therefore shows "Turning off…" until the state changes, and "Still reported as on" after five minutes, a limit chosen from those two tries.

## Turning it on

One `WakeUp` was sent on 2026-12-27, with the owner's word, to a console that the service reported in `ConnectedStandby` ([#263](https://github.com/bizzehdee/seriousx/issues/263)). It has the request of `TurnOff` with `command` "WakeUp".

- The service answered `OK` after 1.0 s, with an `opId`.
- The console list, asked for about every 3 s, still said `ConnectedStandby` after 1 s, and `On` after 5 s.

So the client offers "Turn on" for a console in `ConnectedStandby`, and shows "Turning on…" for up to a minute. What the command does to a console that is already on was not tried: the client does not send it then.

## Not verified

- The service's answers to each error, on the owner's account.
- What "TurnOff" does under each power mode.
- That the IDs are always the same.
- Rate limits: no source names one.
- The licences of five sources come from GitHub's detection; only `xbox-webapi-python`'s LICENSE file was read. `xcloud-rs` has no licence: it was read for reference and nothing is taken from it.
