# T44: Fixtures of the SDP answer and of the ICE reply

## Spec

[spec-TASK-44](../specs/spec-TASK-44.md)

## Work carried out

1. **Capture.** `SignallingClient::with_reply_capture`, and `seriousx record --capture <folder>`, which saves the two raw replies as files. Commit `326969c`.
2. **The owner's run.** `seriousx record --capture captures --seconds 45` on 2026-12-10. The captured files stay on the owner's machine; `/captures/` is ignored by Git.
3. **Fixtures.** `crates/signalling/tests/fixtures/sdp-answer.json` and `ice-candidates.json`: the bodies as the streaming service sent them, with the replacements below.
4. **Tests.** `crates/signalling/tests/recorded_replies.rs` reads both fixtures with the client. `crates/transport/tests/recorded_replies.rs` gives the answer and the five candidates to the `str0m` transport, which accepts them.
5. **Records.** What the replies and the second run show is in [the record of the connection](../docs/decisions/a4-a5-console-connection.md), [the A10 record](../docs/decisions/a10-stream-data-rate.md) and [Protocol](../docs/protocol.md).

## What was replaced

A script outside the repository made the replacements and then checked that none of the original values is left in a fixture.

| Value | Replaced with |
|---|---|
| The console's address on the local network | `192.0.2.10` (RFC 5737) |
| The public address | `203.0.113.30` (RFC 5737) |
| The Teredo address, in both spellings | The example address of RFC 4380 |
| The ICE user name and password | Made-up values of the same length |
| The certificate fingerprint | `00:01:02` to `1F` |
| The session number of the `o=` line | A made-up number |
| The stream identifiers of the `msid` lines | Made-up UUIDs |
| The SSRC numbers and the `cname` | Made-up values |
| The foundation of each candidate of the console's WebRTC library | Made-up numbers |

The foundations are replaced as a precaution: a WebRTC library can compute a foundation from the address of the candidate.

Kept as recorded: the mids, which `str0m` chose at random for the offer of that run; the payload types, the priorities, port 9002, and every other line.

## Deviations from the spec

- The transport test puts the mids of a new offer in place of the recorded mids before it gives the answer to `str0m`, because `str0m` chooses new mids for each offer.

## Verification

| Check | Windows | Linux (WSL Ubuntu 24.04) |
|---|---|---|
| `cargo fmt --all --check` | pass | pass |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | pass | pass |
| `cargo build --workspace --all-targets --locked` | pass | pass |
| `cargo test --workspace --locked` | 240 passed, 0 failed | 257 passed, 0 failed |

Three tests are new in this part, and seven (eight on Linux) in the capture part.

Unverified:

- The fixtures are one answer and one set of candidates, of one console on one network.
- The agent did not see the output of the owner's second run. What the records say about the keepalive is concluded from the length of the video file.
