# A4, A5 and A6: the connection to a console

Run by the owner on 2026-12-10, on Windows, with `seriousx record --output screen.h264 --verbose` on the branch `feat/m3-transport` (commit `fbb72fb`). The owner pasted the output. This file holds no console name, no server ID, no token, no network address and no session description.

Assumptions in [Risks](../risks.md):

- A4: "`str0m` accepts the console's SDP and ICE candidates, and recovers lost packets (NACK and RTX)."
- A5: "`str0m` can set the fixed ID and protocol string of each data channel."
- A6: "The data channel IDs and protocol strings in [Protocol](../protocol.md) are current."

## What was observed

Times are from the log lines of the run.

| Step | Observed |
|---|---|
| Session | Ready 6.9 seconds after the start request. |
| SDP | The answer came 0.6 seconds after the offer, on the second request for it. The client's parser and `str0m` accepted it. |
| ICE | The client sent 1 candidate. The console's 5 candidates came 1.1 seconds later. The transport refused none of them. |
| Connection | Reported at most 0.05 seconds after the candidates arrived. |
| Data channels | `message`, `control` and `input` opened, in-band, with the labels and protocol strings of the reference. The console closed `chat` at once. |
| Handshake | The console answered the `Handshake` message. The client's part was complete 0.27 seconds after it began. |
| After the handshake | The console sent two messages on `message`, with the targets `/streaming/properties/titleinfo` and `/streaming/touchcontrols/showlayoutv2`. The client does not answer them. |
| Video | 578 frames in 9.7 seconds, with no frame after a gap. See [the A10 record](a10-stream-data-rate.md). |
| Keyframe request | The fourth keyframe of the file is picture 282, about 4.7 seconds into the video. The client's first request on the control channel is 5 seconds after the connection work begins. The times agree. |
| Stop | The stop request succeeded. |
| Playback | The owner played the file in VLC and reports that it plays fine. |

## Result

| Assumption | Result |
|---|---|
| A4 | **Holds for the SDP and the candidates.** A console accepts the offer that `str0m` writes, and `str0m` accepts the console's answer and candidates. **Not observed for lost packets:** the run reported no gap, so it does not show a recovery. |
| A5 | **Holds, in the form that A6 left.** The channels open in-band with a protocol string each. No fixed ID is set, and none is needed. |
| A6 | **Confirmed for the labels and protocol strings.** The console completed the handshake on channels opened with them. |

The fallback of A4 and A5, another WebRTC library, is not needed.

## What else the run shows

- **The offer of `str0m` is enough.** It names fewer codecs and header extensions than a browser's offer.
- **No STUN or TURN server is needed** on the owner's network, as in the reference.
- **The address of the default route was the right one** on this machine: the client named one candidate and the connection came up.
- **The replies of the streaming service have the shape that the client's parsers expect**, for the SDP and for the candidates.
- **The `chat` channel can be declared and left alone.** The console closes it, and the stream runs.

## The second run, with the replies captured

The owner ran `seriousx record --capture captures --seconds 45` on 2026-12-10 (commit `326969c`). The agent read the two captured replies and the video file on the owner's machine. It did not see the output of the run. The fixtures in `crates/signalling/tests/fixtures/` are those replies, with every network address and every value of that one session replaced.

**The reply to the offer**

- The body is `{"exchangeResponse": <a JSON text>, "errorDetails": {"code": null, "message": null}}`.
- The JSON text is an object with `sdp`, `sdpType` (`answer`), `messageType` (`answer`), `status` (`success`), and the numbers `control` (3), `input` (9) and `message` (1). These three are the highest versions of the ranges that the client's offer names for each channel protocol.
- The SDP has the three sections of the offer, with the mids of the offer. The lines end with CR LF.
- Video: the console lists H.264 six times, as Constrained Baseline (`42e02a`), Baseline (`42002a`) and Main (`4d002a`), each with packetisation mode 1 and 0, and an RTX payload type for each. Every one has `nack`, `nack pli`, `ccm fir`, `transport-cc` and `goog-remb`. Each names a size of up to 2560 by 1440 at up to 60 frames per second.
- The SDP names level 4.2 (`2a`). The stream itself names level 5.1; see [the A10 record](a10-stream-data-rate.md).
- Audio: Opus at 48 kHz with 2 channels, in both directions, with in-band error correction.
- The console is the passive side of DTLS.

**The reply with the candidates**

- The body has the same outer shape. The JSON text is an array of six objects with `candidate`, `messageType` (`iceCandidate`), `sdpMid` (a text) and `sdpMLineIndex` (a number).
- Three come from the console's WebRTC library, with the mid of the first section of the offer: a host candidate on the local network, a host candidate with a Teredo address, and a server-reflexive candidate with the public address.
- Two are in the form of an SDP line, `a=candidate:... `, with the mid `0`: the local address, and the Teredo address again. The client's parser reads both forms.
- The last one is `a=end-of-candidates`. The client drops it. This is why the first run logged five candidates.
- All use port 9002.

**Keepalive and keyframes**

- The video file has 2676 pictures, about 45 seconds at 60 per second. The recording therefore went on after the keepalive request at 30 seconds: the request did not fail, and its reply did not name an ended session. This is concluded from the file, not read from the output.
- Keyframes are at pictures 1, 2, 4, 283, 582, 882, 1182, 1481, 1785, 1795, 2081 and 2381: one about every 300 pictures, which is one for each request of the client every 5 seconds. Picture 1795 is one more, of unknown cause.

## What this does not settle

- **Loss recovery.** NACK and RTX need a run on a network that loses packets.
  - Found on 2026-12-10 in T57: the video file of the second run misses one whole frame. `frame_num` 42 is absent before picture 2,423, about 40 seconds in, and the stream allows no gap, so a decoder can go on only from the next keyframe. So the network lost packets in that run, and the frame was not recovered in time by NACK and RTX, or `str0m` gave up on it. Which of the two is not known. The output of that run, which the agent did not see, says "Frames after a gap in the stream" when `str0m` marked a frame as following a loss.
- **The status and body of the keepalive reply.** The second run shows only that the reply did not end the recording.
- **Whether the offer may leave out `chat`.** It was declared in this run.
- **Which of the handshake messages the console needs.** All were sent.
- **Which candidate pair carried the stream.** A Teredo address is among the candidates; whether the two IPv4 candidates that the client derives from it are ever the ones that work is not known.
- **Other networks and other console models.** One console on the owner's network was used. The console of [the A9 record](a9-wake-from-sleep.md) is an Xbox Series X; this run does not print the type.
- **A machine with a VPN or several networks**, for the address of the default route.
