# T33: Decision record for assumption A6

## Source

- Phase document: [Phase 4](../tasks/task_phase_4.md).
- Assumption A6 in [Risks](../docs/risks.md): "The data channel IDs and protocol strings in Protocol are current."
- The data channel table in [Protocol](../docs/protocol.md), which names the Greenlight wiki as its source and asks for each value to be confirmed.
- The reference: `xbox-xcloud-player` at commit `a6511a645736f4988f77323284c6f0f36bf93aef`, as fixed by [the reference revision record](../docs/decisions/m2-reference-revision.md).

## Scope

In scope:

- The reference files for the offer, the SDP and ICE exchange, the data channels and their handshakes, archived and indexed in `research/`, with an extract for the phase.
- A decision record: the labels, protocol strings and IDs of the data channels in the current source, and what the source shows about the `chat` channel.
- The data channel section of `docs/protocol.md`, the note for A6 in `docs/risks.md`, and the wording of T36, brought in line with the record.

Out of scope:

- Any code. Any request to the console.
- The `NOTICE` entries. They come with the code that ports the logic (T36 to T41).

## Done when

- The record exists, and every value in it names its file and line in the archived source, or is marked unverified.
- `docs/protocol.md` no longer states a value that the current source does not have.
