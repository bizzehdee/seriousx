# M9: Choosing the stream's resolution

Researched on 2026-12-11 by the code agent, for T132 in [Phase 10](https://github.com/bizzehdee/seriousx/milestone/10). No live run: what each value gives the owner's console is unverified.

## What the references do

Both reference projects choose between two resolutions with one value: the system name in the `x-ms-device-info` header of the session's requests.

| Source | Where | What it does |
|---|---|---|
| `greenlight`, commit `ed35a59` | `packages/player/src/server/index.ts`, line 218 | `os.name` is `windows` when the stream's `resolution` is 1080, else `android`. |
| `greenlight`, same commit | `packages/platform/src/trpc.ts`, line 56; `packages/player/src/types/index.ts`, line 12 | `resolution` takes 720 or 1080, nothing else. The desktop app's setting is `app_lowresolution` (`packages/desktop/renderer/context/userContext.defaults.ts`). |
| `xbox-xcloud-player`, commit `a6511a6` | `src/apiclient.ts`, line 200 | `os.name` is `windows` when `force_1080p` is set (its default), else `android`. |

Neither changes anything else for a resolution. Both also send the client's display size, 1920 by 1080, in `x-ms-device-info` (`displayInfo.dimensions`) and in the message `/streaming/characteristics/dimensionschanged` (with `supportsCustomResolution: true`), and both send the same size whatever the setting. The SDP bitrate limit in `greenlight`'s `sdp.ts` is commented out.

## What this client does

- It sends `os.name` `windows` (`crates/signalling/src/device_info.rs`), and the same 1920 by 1080 display size in the header and in `dimensionschanged` (`crates/transport/src/handshake_messages.rs`).
- The owner's console sent 2560 by 1440 in the recordings of T57 (Windows) and T63 (Linux), after two changes of size at the start of the session ([learning](../../.learnings/console-changes-picture-size-at-session-start.md)).

So the display size the client reports does not cap the stream: it reports 1920 by 1080 and receives 2560 by 1440. The references' label "1080" for `windows` is the size they assumed, not a cap.

## Result

**The client can choose between two levels, by the system name: `windows`, which gives the console's own output size (2560 by 1440 on the owner's console), and `android`, which the references label 720p.** No source shows a way to ask for a size in between, or for a size above the console's output.

## Not verified

- What `android` gives the owner's console: the references' label is 720p, but no run of this client has measured it.
- Whether `android` changes anything else in the session, such as the touch controls the service offers to a phone (the references send no touch messages for it), or the codec.
- Whether other values of `os.name` exist that give other sizes: none appears in the sources.
