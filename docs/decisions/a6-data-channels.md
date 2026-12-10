# A6: the data channels in the current reference source

Checked on 2026-12-10 by reading the reference source. No request was sent to a console.

Assumption A6 in [Risks](../risks.md): "The data channel IDs and protocol strings in [Protocol](../protocol.md) are current." The values there came from the Greenlight wiki, which marks itself as outdated: `input` 3, `control` 4, `message` 5, `chat` 6.

The reference is `xbox-xcloud-player` at commit `a6511a645736f4988f77323284c6f0f36bf93aef`. The details, with file and line, are in [the extract](../../research/extracts/xbox-xcloud-player-transport.md#2-the-data-channels).

## Result

**The protocol strings are current. The IDs are not in the source.**

| Label | Protocol string | Ordered | Wiki ID | ID in the source |
|---|---|---|---|---|
| `chat` | `chatV1` | yes | 6 | None |
| `control` | `controlV1` | yes | 4 | None |
| `input` | `1.0` | yes | 3 | None |
| `message` | `messageV1` | yes | 5 | None |

- The reference creates each channel with a label, a protocol string and `ordered: true`. It sets no `id` and no `negotiated` flag. The browser therefore picks the stream IDs and opens each channel in-band, with a DCEP message that carries the label and the protocol string.
- The channels are created in the order `chat`, `control`, `input`, `message`.
- `greenlight` at commit `ed35a59dbf3ab600a57da480983bb681f5520ac9` creates its channels with the same call.
- The console tells the channels apart by something the client sends in-band. The label and the protocol string are the only candidates in the source. Which of the two the console reads is unverified.

A6 is false for the IDs and true for the protocol strings. The response in [Risks](../risks.md) applies: take the values from the current source.

## The `chat` channel

The task asks whether the console needs the `chat` channel to be declared. The source cannot answer that. It shows this:

- The reference always creates `chat`, first of the four, and never without it.
- The body of the SDP request names `chat` twice: a `chat` version range and a `chatConfiguration` object.
- The audio transceiver is `sendrecv`, although the reference sends no audio until the user starts the microphone. Starting the microphone sends a second offer.
- Nothing is ever sent on the `chat` channel itself.

## Decision

1. The client opens the four channels in-band, with the labels and protocol strings above, in the reference's order. It sets no stream ID.
2. The client declares `chat` and sends nothing on it. Voice chat stays out of scope for version 1. This follows the reference, which is the only configuration known to work.
3. The fixed IDs leave [Protocol](../protocol.md).

Assumption A5 named "the fixed ID" of each channel. With this result the client needs the in-band form instead. [The `str0m` desk check](m3-str0m-desk-check.md#data-channels-a5) shows that `str0m` 0.26.0 has both forms.

## Unverified

Only a session with a console can show these. They belong to task T45.

- That the channels open when `str0m` picks the stream IDs.
- Whether the console needs `chat`, and whether it reads the label, the protocol string or both.
- Whether the order of the channels matters.
