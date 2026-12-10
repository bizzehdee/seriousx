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

## What this does not settle

- **Loss recovery.** NACK and RTX need a run on a network that loses packets.
- **The keepalive request.** The run lasted 10 seconds and the first keepalive is due after 30.
- **Whether the offer may leave out `chat`.** It was declared in this run.
- **Which of the handshake messages the console needs.** All were sent.
- **Which candidate pair carried the stream**, and whether a Teredo address was among the candidates. The client does not log candidates.
- **Other networks and other console models.** One console on the owner's network was used. The console of [the A9 record](a9-wake-from-sleep.md) is an Xbox Series X; this run does not print the type.
- **A machine with a VPN or several networks**, for the address of the default route.
