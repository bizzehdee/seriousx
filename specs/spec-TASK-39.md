# T39: Connection

## Source

- Phase document: [Phase 4](../tasks/task_phase_4.md).
- [The extract](../research/extracts/xbox-xcloud-player-transport.md#4-the-ice-exchange): `src/lib/ice.ts` and `src/lib/teredo.ts` of `xbox-xcloud-player` at commit `a6511a645736f4988f77323284c6f0f36bf93aef`.

## Scope

In scope, in `crates/transport`:

- Apply the SDP answer and the console's candidates.
- Report the connection, and each data channel as it opens, by its label.
- Read a candidate with or without the `a=` prefix.
- The two extra IPv4 candidates that the reference derives from a Teredo address, with a `NOTICE` entry. The client's socket is IPv4 only, so these may be the only usable candidates of a console that names a Teredo address.
- Send on an open channel, and ask for a keyframe.

Out of scope:

- The handshakes on the channels (T40).

## Differences from the reference

- The reference treats every address that starts with the text `2001` as Teredo. The client checks the Teredo prefix `2001:0000::/32` of RFC 4380.

## Done when

- The loopback test of T35 also shows: the four channels open with the labels and protocol strings of the reference, a message arrives in each direction, and a keyframe request reaches the peer.
- Unit tests cover the candidate forms and the Teredo addresses.
