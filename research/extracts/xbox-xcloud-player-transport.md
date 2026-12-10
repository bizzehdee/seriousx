# The WebRTC connection of `xbox-xcloud-player`

Extract for phase 4 (offer, SDP and ICE exchange, data channels, handshakes, keepalive). Source: `research/sources/xbox-xcloud-player-a6511a64/`, commit `a6511a645736f4988f77323284c6f0f36bf93aef`. Line numbers refer to the archived files. The requests use the host, token and headers of [the session requests](xbox-xcloud-player-session-requests.md).

The reference runs in a browser. The browser writes the offer and performs ICE, DTLS and SCTP. The source shows only what the reference asks the browser for.

## 1. The offer

`src/player.ts`:

- The peer connection has an empty configuration: no STUN or TURN server (line 21).
- Four data channels are created as field values, before the constructor body runs, in this order: `chat`, `control`, `input`, `message` (lines 22 to 27). A `debug` channel exists as a class and is commented out (line 1).
- One audio transceiver with direction `sendrecv` (line 54).
- One video transceiver with direction `recvonly` (line 55), with a codec preference (line 56).
- `createOffer` asks to receive audio and video (lines 88 to 91).

`src/lib/sdp.ts`:

- Video codec preference (`getDefaultCodecPreferences`, lines 56 to 93): H.264 with `profile-level-id=4d...` first, then `42e...`, then `420...`. After them: ulpfec, flexfec, VP9, VP8. No other H.264 profile is offered.
- The offer text is changed in one way by default: `useinbandfec=1` becomes `useinbandfec=1; stereo=1` (lines 43 to 46).
- A `b=AS:` line is added only when a bitrate is set. The defaults are 0, so none is added (lines 33 to 41; `src/player.ts`, lines 29 to 34).
- The answer is applied unchanged (lines 51 to 54).

## 2. The data channels

`src/lib/channel.ts`, line 11: `createDataChannel(name, config)`. The configuration of each channel has `protocol` and `ordered` only. No channel sets `id` or `negotiated`, so the browser picks the stream IDs and opens each channel in-band.

| Label | Protocol string | Ordered | File |
|---|---|---|---|
| `chat` | `chatV1` | yes | `src/channel/chat.ts`, lines 20 to 29 |
| `control` | `controlV1` | yes | `src/channel/control.ts`, lines 22 to 31 |
| `input` | `1.0` | yes | `src/channel/input.ts`, lines 24 to 33 |
| `message` | `messageV1` | yes | `src/channel/message.ts`, lines 9 to 18 |

`greenlight` at commit `ed35a59dbf3ab600a57da480983bb681f5520ac9` creates its channels with the same call (`packages/player/src/client/lib/channel/channel.ts`, line 11).

A text sent on a channel is sent as UTF-8 bytes, so every message is binary (`src/lib/channel.ts`, lines 56 to 60).

## 3. The SDP exchange

`src/lib/stream.ts`, lines 80 to 136 and 162 to 176:

1. `POST <sessionPath>/sdp` with this body. `sdp` is the offer text.

```json
{
  "messageType": "offer",
  "sdp": "<offer>",
  "requestId": "1",
  "configuration": {
    "chatConfiguration": {
      "bytesPerSample": 2,
      "expectedClipDurationMs": 20,
      "format": { "codec": "opus", "container": "webm" },
      "numChannels": 1,
      "sampleFrequencyHz": 24000
    },
    "chat": { "minVersion": 1, "maxVersion": 1 },
    "control": { "minVersion": 1, "maxVersion": 3 },
    "input": { "minVersion": 1, "maxVersion": 9 },
    "message": { "minVersion": 1, "maxVersion": 1 },
    "reliableinput": { "minVersion": 9, "maxVersion": 9 },
    "unreliableinput": { "minVersion": 9, "maxVersion": 9 }
  }
}
```

2. `GET <sessionPath>/sdp` every 500 ms. Status 204 means "not yet". A failed request is tried again. There is no time limit.
3. The reply has a field `exchangeResponse`. Its value is a JSON text. The `sdp` field of that text is the answer (`src/example/stream.ts`, line 123).

## 4. The ICE exchange

`src/example/stream.ts`, lines 125 to 137; `src/lib/stream.ts`, lines 178 to 208:

1. The local candidates are collected after the answer is applied. Each one becomes a JSON **text** with the fields `candidate`, `sdpMid`, `sdpMLineIndex` and `usernameFragment`.
2. `POST <sessionPath>/ice` with the body `{ "candidates": [ "<text>", ... ] }`. The array holds the texts, not objects.
3. `GET <sessionPath>/ice` every 1000 ms. Status 204 means "not yet".
4. The reply has a field `exchangeResponse`. Its value is a JSON text: an array of objects with `candidate`, `sdpMid` and `sdpMLineIndex`.

`src/lib/ice.ts`, lines 24 to 55, for each remote candidate:

- A candidate whose text is `a=end-of-candidates` is skipped.
- The candidate is split at spaces. When the fifth part starts with `2001`, the address is a Teredo address. Two more candidates are added before it, with the IPv4 address taken from the Teredo address: one on port 9002 and one on the port taken from the Teredo address. Their text is `a=candidate:10 1 UDP 1 <ip> 9002 typ host ` and `a=candidate:11 1 UDP 1 <ip> <port> typ host `.
- The candidate itself is added unchanged.

`src/lib/teredo.ts`, lines 10 to 21: split the address at `:`. The IPv4 address is groups 7 and 8, each byte inverted. The port is group 6, inverted as a 16-bit number.

## 5. The handshakes

The order comes from `src/channel/message.ts`:

1. When the `message` channel opens, the client sends a `Handshake` message with `version` `messageV1`, a fixed `id` and `cv` `"0"` (lines 20 to 29).
2. The console answers with a message of type `HandshakeAck` (line 36). Then the client does three things (lines 39 to 42):
   - **Control** (`src/channel/control.ts`, lines 43 to 59): sends `{"message":"authorizationRequest","accessKey":<fixed key>}`, then `gamepadChanged` for index 0 with `wasAdded` true, then the same with `wasAdded` false. It then sends `{"message":"videoKeyframeRequested","ifrRequested":true}` every `keyframe_interval` seconds; the default is 5.
   - **Input** (`src/channel/input.ts`, lines 43 to 51): sends one client metadata packet, below.
   - **Message** (`sendConfig`, lines 56 to 105): sends six messages of type `Message`, each with a new version 4 UUID as `id`, a `target` path, `cv` `""` and a `content` that is a JSON text. The targets are the system UI configuration, the client app install ID, the orientation, the touch setting, the device capabilities and the dimensions (1920 by 1080).
3. Later messages from the console (`src/channel/message/handler.ts`): a `TransactionStart` or `Message` with target `/streaming/sessionLifetimeManagement/serverInitiatedDisconnect` is answered with `TransactionComplete` and the connection is closed (lines 17 to 20). A `ShowMessageDialog` transaction is answered with `{ "Result": 0 }` or `{ "Result": 1 }` (lines 63 to 72).

The fixed `id` of the handshake, the access key and the install ID are constants in the files named above. They are not repeated here.

### The client metadata packet

`src/channel/input/packet.ts`, lines 101 to 105 and 371 to 397. 15 bytes, little-endian:

| Offset | Size | Value |
|---|---|---|
| 0 | 2 | Report type. `ClientMetadata` is 8. |
| 2 | 4 | Sequence number. The first packet has 0. |
| 6 | 8 | Time in milliseconds since the page loaded, as a 64-bit float. |
| 14 | 1 | Maximum touch points. At least 1. |

Every later input packet has the same 14-byte header, and sequence numbers that start at 1 (`src/channel/input/queue.ts`, lines 101 to 104).

### Packets from the console on `input`

`src/channel/input.ts`, lines 53 to 97. The first byte is the report type.

- `ServerMetadata` (16): video height as a 32-bit number at offset 2, width at offset 6.
- `Vibration` (128): the rumble report. Its fields are in lines 61 to 73.

## 6. Keepalive

`POST <sessionPath>/keepalive` with an empty body, every 30 seconds (`src/lib/stream.ts`, lines 211 to 219; `src/example/stream.ts`, lines 66 to 76). The interval stops when the reply has `code` `SessionNotActive` or `SessionNotFound`.

## Not in the source

- The stream IDs of the data channels. The browser picks them.
- The order of the media sections in the offer. The browser decides it.
- The text of the console's answer and of its candidates.
- Whether the console needs the `chat` channel, the `sendrecv` audio direction, or the repeated keyframe request.
