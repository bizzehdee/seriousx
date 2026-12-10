# The session requests of `xbox-xcloud-player`

Extract for phase 3 (console list, session start, session state, MSAL delivery). Source: `research/sources/xbox-xcloud-player-a6511a64/`, commit `a6511a645736f4988f77323284c6f0f36bf93aef` of 2025-11-04. Line numbers refer to the archived files. The failure state comes from `greenlight`, commit `ed35a59dbf3ab600a57da480983bb681f5520ac9`.

## Host and token

- **Host:** the `baseUri` of the default region of the xHome streaming token (`src/bin/server.ts`, line 58). It is not a fixed host.
- **Token:** the xHome streaming token (`gsToken`), sent as `Authorization: Bearer <token>` (`src/apiclient.ts`, lines 98, 126, 155). The same token is used for every request below, the console list included.

## Headers of every request

`src/apiclient.ts`, lines 93 to 99 (GET), 121 to 127 (POST), 150 to 156 (DELETE):

| Header | Value |
|---|---|
| `Accept` | `application/json` |
| `Content-Type` | `application/json` |
| `X-Gssv-Client` | `XboxComBrowser` |
| `X-MS-Device-Info` | A JSON text, below |
| `Authorization` | `Bearer` and the streaming token |

`X-MS-Device-Info` (`getDeviceInfo`, lines 172 to 220) describes a browser:

```json
{"appInfo":{"env":{"clientAppId":"www.xbox.com","clientAppType":"browser","clientAppVersion":"21.1.98","clientSdkVersion":"8.5.3","httpEnvironment":"prod","sdkInstallId":""}},"dev":{"hw":{"make":"Microsoft","model":"unknown","sdktype":"web"},"os":{"name":"windows","ver":"22631.2715","platform":"desktop"},"displayInfo":{"dimensions":{"widthInPixels":1920,"heightInPixels":1080},"pixelDensity":{"dpiX":2,"dpiY":2}},"browser":{"browserName":"chrome","browserVersion":"119.0"}}}
```

`os.name` is `windows` when the option `force_1080p` is true, which is the default, and `android` otherwise (line 200). The option's name says what the value is for.

## 1. Console list

`getConsoles`, line 56: `GET /v6/servers/home`.

Response (`ConsolesResponse` and `Console`, lines 17 to 32; example in `tests/apiclient.ts`, lines 23 to 38):

```json
{
  "totalItems": 1,
  "results": [{
    "deviceName": "ConsoleName",
    "serverId": "F000000000000000",
    "powerState": "ConnectedStandby",
    "consoleType": "XboxSeriesX",
    "playPath": "v5/sessions/home/play",
    "outOfHomeWarning": false,
    "wirelessWarning": false,
    "isDevKit": false
  }],
  "continuationToken": null
}
```

The reference does not use `continuationToken`. `powerState` and `consoleType` are text; the only values seen in the source are those of the example.

## 2. Session start

`startStream`, lines 59 to 86: `POST /v5/sessions/home/play` with the body:

```json
{
  "clientSessionId": "",
  "titleId": "",
  "systemUpdateGroup": "",
  "settings": {
    "nanoVersion": "V3;WebrtcTransport.dll",
    "enableOptionalDataCollection": false,
    "enableTextToSpeech": false,
    "highContrast": 0,
    "locale": "en-US",
    "useIceConnection": false,
    "timezoneOffsetMinutes": 120,
    "sdkType": "web",
    "osName": "windows"
  },
  "serverId": "<serverId of the console>",
  "fallbackRegionNames": []
}
```

`locale` is the client's option, default `en-US` (line 37). `timezoneOffsetMinutes` is the constant 120.

Response (`StartStreamReponse`, lines 11 to 15; example in `tests/apiclient.ts`, lines 57 to 61):

```json
{ "sessionId": "00000000-0000-0000-0000-000000000000", "sessionPath": "v5/sessions/home/00000000-0000-0000-0000-000000000000", "state": "Provisioning" }
```

Every later request uses `/` followed by `sessionPath` (`src/lib/stream.ts`, line 31).

## 3. Session state

`refreshState`, `src/lib/stream.ts`, lines 48 to 66: `GET /<sessionPath>/state`, repeated every 500 ms (`waitForState`, lines 34 to 46). Response: `{ "state": "<name>" }`.

States the reference names (line 11): `New` (before the first poll, never sent by the service), `Provisioning`, `Provisioned`, `ReadyToConnect`, `Error`.

Order (`src/example/stream.ts`, lines 59 to 93):

1. `Provisioning`: keep polling.
2. `ReadyToConnect`: send the MSAL token (request 4) and keep polling.
3. `Provisioned`: the session is ready. The WebRTC connection starts here.

The reference has no time limit and does not read a reason for a failure.

`greenlight` (`packages/desktop/main/helpers/streammanager.ts`, lines 161 to 208) handles two more states:

- `Failed`, with `errorDetails: { code, message }` in the same response (lines 201 to 203).
- `WaitingForResources`, a queue for xCloud (lines 189 to 199).

It stops polling when the state request answers HTTP 404, which it reads as "session not found" (line 213).

## 4. MSAL token delivery

`sendMSALAuth`, `src/lib/stream.ts`, lines 221 to 225: `POST /<sessionPath>/connect` with the body `{ "userToken": "<MSAL token>" }`. The MSAL token is the `access_token` of the MSAL request (`lpt` in `xal-node`, `src/msal.ts`, line 113). It is requested when the state becomes `ReadyToConnect`, not before.

## Reading a response

`get`, `post` and `delete` (`src/apiclient.ts`, lines 88 to 170) parse the body as JSON. A body that is not JSON with a 2xx status gives `{ status }`; with another status it is an error. The reference does not treat HTTP 401 in a special way.

## Not in this extract

SDP (`/sdp`), ICE (`/ice`), keepalive (`/keepalive`, every 30 s in the example) and stop (`DELETE /<sessionPath>`) are in the archived `src/lib/stream.ts`, for phase 4.
