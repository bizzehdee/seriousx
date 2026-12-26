# Signalling and streaming protocol

Remote Play uses WebRTC. Sign-in and session setup go through Microsoft servers. Video and audio travel directly between the console and the client.

Microsoft does not document this API. The source of truth is the code of [`xbox-xcloud-player`](https://github.com/unknownskl/xbox-xcloud-player) (MIT licence). Read the current source for every endpoint, header, message format and packet layout. Do not rely on this document for exact values.

## Expected session flow

1. Request the console list from the xHome streaming server of the region, with the streaming token.
2. Send a "play" request for the selected console to the same server.
3. Poll the session state. Send the MSAL token when the state asks for it.
4. Continue to poll until the session is ready.
5. Create a WebRTC offer that includes the data channels. Send the SDP with a POST request to the `sdp` path of the session. Ask the same path for the answer every 500 ms; HTTP 204 means "not yet". The client stops after a time limit, which the reference does not have. The reply is `{"exchangeResponse": <JSON text>, "errorDetails": {...}}`. The JSON text holds the answer in `sdp`, and the version of each channel protocol that the console chose, in `control`, `input` and `message`.
6. Exchange ICE candidates. Send the client's candidates with a POST request to the `ice` path of the session, each as a JSON text. Ask the same path for the console's candidates every 1000 ms; HTTP 204 means "not yet". The same time limit applies. The reply has the same outer shape, and its JSON text is an array. A console sends candidates in two forms: those of its WebRTC library, and lines of the form `a=candidate:...` with the mid `0`, one of them with a Teredo address. The last entry is `a=end-of-candidates`. Recorded replies are in `crates/signalling/tests/fixtures/`.
7. Wait for the connection and for the data channels to open.
8. Complete the handshake. It starts on the `message` channel: the client sends a `Handshake` message and the console answers `HandshakeAck`. The client then sends the authorisation request and two gamepad messages on `control`, the client metadata packet on `input`, and six configuration messages on `message`. While the stream runs, the client asks for a keyframe on `control` every 5 seconds, as the reference does. After the handshake the console sends a `titleinfo` message and a `showlayoutv2` message on `message`; neither needs an answer. Their fields are in [the record of the console's messages](decisions/m3-console-messages.md).
9. Send a keepalive request every 30 seconds: a POST request with an empty body to the `keepalive` path of the session. Stop when the reply has the code `SessionNotActive` or `SessionNotFound`.

To end a session, the client sends a delete request for the path of the session.

### A cloud session

Xbox Cloud Gaming uses the same flow, checked with one stream ([record](decisions/cloud-gaming.md)). The differences are:

- The streaming token is that of the offering `xgpuweb`, or of `xgpuwebf2p`, the free games, when the first refuses the account. Each has a server of its own that issues it, and names the regions.
- There is no console list. The "play" request goes to `/v5/sessions/cloud/play` with the game's `titleId` and an empty `serverId`.
- Every later request uses the path that the answer gives.
- The state can be `WaitingForResources` while there is no free server, after the references: no wait has been seen. The client then asks for the state every 5 seconds, and one time for `/v1/waittime/<titleId>`, whose `estimatedTotalWaitTimeInSeconds` is the time to show.

## Media

- Video: H.264.
- Audio: Opus.

## Data channels

The console expects four data channels. Each has a label and a protocol string. The client opens them in-band, in the order of the table, and sets no stream ID. The values come from the current reference source; see [the A6 record](decisions/a6-data-channels.md). The fixed IDs of the Greenlight wiki are not in that source.

| Channel | Protocol string | Purpose |
|---|---|---|
| `chat` | `chatV1` | Voice chat. Out of scope for version 1. The client declares the channel and sends nothing on it. The console closes it at once. |
| `control` | `controlV1` | Session control, for example keyframe requests. |
| `input` | `1.0` | Gamepad state to the console. Rumble from the console. |
| `message` | `messageV1` | JSON messages between client and console. |

## Input

- Port the binary input packet format from the reference code.
- Send a packet when the gamepad state changes. Do not wait for the next video frame.

## Open questions

None. The unverified assumptions about the protocol (A4 to A6, A9, A10) are in [Risks](risks.md).

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-12-26 | Added | The queue of a cloud session (#235). |
| 2026-12-26 | Added | How a session of Xbox Cloud Gaming differs from one on a console (#234). |
| 2026-12-10 | Changed | Step 8: the two messages that the console sends after the handshake. |
| 2026-12-10 | Changed | Steps 5 and 6: the shape of the replies, from the recorded ones. |
| 2026-12-10 | Changed | The console closes the `chat` channel, from the owner's run. |
| 2026-12-10 | Changed | Step 8: the handshake of the reference, which starts on the message channel. |
| 2026-12-10 | Changed | Step 9: the keepalive request of the reference. |
| 2026-12-10 | Changed | Step 6: the ICE requests of the reference. |
| 2026-12-10 | Changed | Step 5: the SDP requests of the reference, and the client's time limit. |
| 2026-12-10 | Changed | Data channels: labels and protocol strings from the current reference source, opened in-band. The fixed IDs are removed. |
| 2026-12-10 | Added | The request that ends a session. |
| 2026-12-10 | Changed | Steps 1 to 4 follow the reference: the console list uses the streaming token, and the MSAL token is sent before the session is ready. See [the reference revision](decisions/m2-reference-revision.md). |
| 2026-12-10 | Created | Session flow, media, data channels and input rules from the owner's handover. |
