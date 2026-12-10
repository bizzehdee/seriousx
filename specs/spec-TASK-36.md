# T36: SDP offer

## Source

- Phase document: [Phase 4](../tasks/task_phase_4.md).
- [The extract](../research/extracts/xbox-xcloud-player-transport.md#1-the-offer): `src/player.ts` and `src/lib/sdp.ts` of `xbox-xcloud-player` at commit `a6511a645736f4988f77323284c6f0f36bf93aef`.
- [The A6 record](../docs/decisions/a6-data-channels.md) and [the `str0m` desk check](../docs/decisions/m3-str0m-desk-check.md).
- The owner's approval of 2026-12-10: `str0m` 0.26.0 with default features off and the feature `aws-lc-rs`.

## Scope

In scope, in `crates/transport`:

- The dependency `str0m`, pinned, with the approved features.
- The `str0m` configuration: H.264 as the only video codec and Opus as the only audio codec.
- The offer: one audio section with direction `sendrecv`, one video section with direction `recvonly`, and the four data channels with their labels and protocol strings, opened in-band, in the reference's order.
- The labels and protocol strings of the channels, in one place.

Out of scope:

- The socket and the loop (T35). The answer and the candidates (T39).
- The `stereo=1` change that the reference makes to the offer. Audio is phase 6.

## Differences from the reference

- A browser offers every H.264 profile it has, ulpfec, flexfec, VP9 and VP8. The client offers the H.264 profiles of `str0m` and nothing else, because it can decode nothing else.
- The order of the sections is `str0m`'s: audio, video, data. The order a browser writes is not in the source.

## Done when

- Tests pass on Windows and Linux that read the offer text: the three sections, the directions, H.264 with NACK and RTX, Opus, and no other video codec.
