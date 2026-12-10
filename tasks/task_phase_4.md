# Phase 4: Transport without a window (M3)

## Goal

Exchange the SDP and the ICE candidates with the streaming server. Connect WebRTC with `str0m`. Open the data channels. Assemble H.264 frames and write them to a file. This phase delivers the transport half of the [Video stream](../docs/features.md#video-stream). It carries the highest risk, so it must finish before any UI work. Verify assumptions A4, A5, A6 and A10 in [Risks](../docs/risks.md) when the phase starts. The owner must run the acceptance test against the real console.

## Tasks

- [x] T32: Decision record for the current `str0m` release: its version, licence, maintenance state, and its API for a data channel with a fixed ID and protocol string, for NACK and for RTX. This is the desk check for assumptions A4 and A5.
- [x] T33: Decision record for assumption A6: the data channel IDs and protocol strings in the current `xbox-xcloud-player` source, and whether the console needs the `chat` channel to be declared.
- [x] T34: Transport trait in `core`, so that `str0m` can be replaced.
- [x] T35: `str0m` transport driver: one loop that owns the UDP socket and the timers, with no queue between the socket and `str0m`.
- [x] T36: SDP offer with H.264 video, Opus audio and the data channels with their labels and protocol strings, opened in-band.
- [x] T37: SDP exchange in `signalling`: send the offer to the streaming server and return the answer.
- [x] T38: ICE exchange in `signalling`: send the client's candidates and return the console's candidates.
- [x] T39: Connection: apply the answer and the candidates, and report when the connection and the `input`, `control` and `message` channels are open.
- [x] T40: Handshake on the control channel and on the input channel, ported from the reference code, with its `NOTICE` entry.
- [x] T41: Keepalive requests at the interval that the reference code uses.
- [x] T42: H.264 frame assembly: one complete Annex B frame per video frame, with the arrival time of its last packet.
- [x] T43: `seriousx` subcommand that connects to a console and writes the assembled H.264 frames to a file.
- [x] T44: Recorded SDP answer and ICE responses with every token and network address removed, as fixtures for the tests. Needs the owner.
- [x] T45: Decision records for assumptions A4 and A5 against the real console, and for A10 with the measured stream bitrate. Needs the owner.
- [x] T46: Acceptance run: `ffplay` plays the file and shows the console screen. Needs the owner.
- [x] T105: `seriousx record --capture` also saves each message that the console sends on the `message` channel, and a record of the shape of the `titleinfo` and `showlayoutv2` messages. The record needs a run by the owner.

## Done when

- `ffplay` plays the file and shows the console screen.

## Open questions

None.

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-12-10 | Changed | T105 done: the record of the console's messages, from the owner's run. Every task of the phase is done. |
| 2026-12-10 | Added | T105, as the owner asked: the capture of the console's messages. Its code exists; its record needs one run by the owner. |
| 2026-12-10 | Changed | T44 done: the fixtures of the recorded replies, and their tests. Every task of the phase is done. |
| 2026-12-10 | Changed | T44: the capture option exists. The fixtures need one more run by the owner. |
| 2026-12-10 | Changed | T46 done: the owner played the recorded file in VLC, not `ffplay`. T44 is the open task of the phase. |
| 2026-12-10 | Changed | T45 done, from the owner's first run of `seriousx record`. Loss recovery (part of A4) stays unverified. |
| 2026-12-10 | Changed | T43 done: `seriousx record`, tested with a scripted transport and not yet against a console. |
| 2026-12-10 | Changed | T40 done, with a test double and not yet against a console. |
| 2026-12-10 | Changed | T35, T36, T39 and T42 done, against a second `str0m` peer and not yet against a console. |
| 2026-12-10 | Changed | T41 done. The timer that sends the keepalive belongs to T43. |
| 2026-12-10 | Changed | T38 done. |
| 2026-12-10 | Changed | T37 done. |
| 2026-12-10 | Changed | T34 done. |
| 2026-12-10 | Changed | T32 done. |
| 2026-12-10 | Changed | T33 done. T36 no longer names fixed data channel IDs, because the reference source has none. |
| 2026-12-10 | Changed | Tasks T32 to T46 drafted. The phase now includes the SDP and ICE exchange, as the owner decided. |
| 2026-12-10 | Created | Goal and done conditions from milestone M3 of the owner's handover. |
