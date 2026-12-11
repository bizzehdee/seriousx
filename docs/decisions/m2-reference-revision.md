# M2: the `xbox-xcloud-player` revision in use

Checked on 2026-12-10, without any live request.

## The revision

| Fact | Value | Evidence |
|---|---|---|
| Repository | `unknownskl/xbox-xcloud-player`, not archived | GitHub API |
| Commit | `a6511a645736f4988f77323284c6f0f36bf93aef`, 2025-11-04, the newest on `main` | GitHub API |
| Version | `1.0.0-beta7` | `package.json` |
| Licence | MIT, **declared in `package.json` only**. The repository has no `LICENSE` file at this commit, and the GitHub API reports no licence. | `package.json`, the root tree of the commit |
| Author | Jim Kroon (UnknownSKL) | `package.json` |

Its code is read in the project's repository at that commit; `research/sources/xbox-xcloud-player-a6511a64/` keeps only its README and `package.json`.

## Where each request of phase 3 is

| Request | File | Function |
|---|---|---|
| Console list | `src/apiclient.ts` | `getConsoles` |
| Session start | `src/apiclient.ts` | `startStream` |
| Common headers and device information | `src/apiclient.ts` | `get`, `post`, `getDeviceInfo` |
| Session state | `src/lib/stream.ts` | `refreshState`, `waitForState` |
| MSAL token delivery | `src/lib/stream.ts` | `sendMSALAuth` |
| The order of the steps, the host and the token | `src/example/stream.ts`, `src/bin/server.ts` | |

Every value is in [the extract](../../research/extracts/xbox-xcloud-player-session-requests.md).

## Differences from the plan

1. **The console list uses the streaming token, not the web token.** The request goes to the xHome streaming host of the region, `GET /v6/servers/home`, with the same token as the session requests. [Protocol](../protocol.md) and task T23 said "web token". Nothing in phase 3 uses the web token.
2. **The host is not fixed.** It is the `baseUri` of the default region in the streaming token's response.
3. **The MSAL token is sent before the session is ready.** The order is `Provisioning`, then `ReadyToConnect` (send the MSAL token), then `Provisioned` (ready). The plan listed "poll until ready" before "send the MSAL token".
4. **The reference reads no failure reason and has no time limit.** `greenlight` (commit `ed35a59d`, MIT with a `LICENSE` file) reads `errorDetails` with `code` and `message` from a state `Failed`. T25 takes the failure shape from `greenlight` and sets its own time limit.
5. **The requests describe the client as a browser.** `X-Gssv-Client: XboxComBrowser`, and an `X-MS-Device-Info` header that names `www.xbox.com`, Chrome and Windows. The operating system name `windows` is what selects 1080p in the reference (`force_1080p`). Whether the service accepts other values is not known.

## For the owner

- **Licence.** Code is ported under a licence that is declared in `package.json` and has no licence text in the repository. `NOTICE` will say so for each entry from this project.
- **Browser identity.** Point 5 is a matter for the terms-of-service check of risk K3, which is the owner's decision.

## Unverified

- Every request against the real service. Phase 3 ends with the owner's acceptance run (T31).
- The values of `powerState` and `consoleType` other than the one example in the reference's test.
- The states that the xHome service really sends, and the shape of a failure.
