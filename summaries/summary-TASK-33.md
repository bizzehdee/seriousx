# T33: Decision record for assumption A6

## Spec

[spec-TASK-33](../specs/spec-TASK-33.md)

## Work carried out

1. **Sources.** Archived the reference files for the offer, the ICE handling, the data channels and their handshakes, and two `greenlight` files for comparison. They are listed in [the research index](../research/index.md).
2. **Extract.** [The WebRTC connection of `xbox-xcloud-player`](../research/extracts/xbox-xcloud-player-transport.md): the offer, the SDP and ICE requests, the data channels, the handshakes and the keepalive.
3. **Decision record.** [A6: the data channels in the current reference source](../docs/decisions/a6-data-channels.md).
4. **Plan documents.** The data channel section of [Protocol](../docs/protocol.md), the note for A6 in [Risks](../docs/risks.md), and the wording of T36 in [Phase 4](../tasks/task_phase_4.md).

## Result

A6 is false for the IDs and true for the protocol strings. The reference sets a label, a protocol string and `ordered` for each channel, and no ID. The browser opens each channel in-band. The client will do the same, in the reference's order: `chat`, `control`, `input`, `message`.

The source cannot say whether the console needs the `chat` channel. The reference always declares it, so the client declares it and sends nothing on it.

## Deviations from the spec

None.

## Verification

No code changed, so no test was run for this task. Every value in the record was read from the archived source at the named commit.

Unverified, for task T45:

- That the channels open when `str0m` picks the stream IDs.
- Whether the console needs `chat`, and whether it reads the label, the protocol string or both.
- Whether the order of the channels matters.

## Follow-up

- The extract also covers what tasks T36 to T41 port. Each of those tasks adds its own `NOTICE` entry.
- The reference adds two extra candidates for a Teredo address. Task T39 must decide whether to port that.
