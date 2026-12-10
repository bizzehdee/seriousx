# T32: Decision record for the current `str0m` release

## Spec

[spec-TASK-32](../specs/spec-TASK-32.md)

## Work carried out

1. **Decision record.** [A4 and A5 desk check: `str0m` 0.26.0](../docs/decisions/m3-str0m-desk-check.md).
2. **Advisories.** The OSV query for ten crates of the `str0m` 0.26.0 dependency tree, archived and listed in [the research index](../research/index.md).
3. **Risks.** The notes for A4 and A5 in [Risks](../docs/risks.md).

## Result

- `str0m` 0.26.0 was published on 2026-11-22. Its licence is `MIT OR Apache-2.0`. The repository is active and the queried crates have no advisory.
- A5 holds at the desk. A data channel can have a chosen stream ID and a protocol string. The in-band form, which [the A6 record](../docs/decisions/a6-data-channels.md) shows the client needs, exists too.
- A4 holds at the desk for NACK and RTX on received video. Whether `str0m` accepts the console's SDP and candidates is unverified.
- The recommended dependency line is `str0m = "=0.26.0"` with `default-features = false` and the feature `aws-lc-rs`: 34 new packages, and no second crypto implementation.

## Deviations from the spec

None.

## Verification

No code changed, so no test was run for this task. `str0m` was not compiled. The statements about its API come from reading the release's source in the `cargo` registry cache.

The package counts come from `cargo tree` on a scratch project outside the repository. They count package names that `Cargo.lock` does not have today.

Unverified, for task T45:

- That `str0m` parses the console's SDP answer and completes ICE, DTLS and SCTP with it.
- That the console accepts the offer `str0m` writes.
- That the console sends RTX and answers NACK.
- Whether `str0m` or its dependencies contain unsafe code. This was not checked.

## Follow-up

- The owner approves the dependency before task T35 adds it.
- `MediaData::network_time` is the arrival time of the first packet of a frame. Task T42 needs the last, so the driver records it.
- `Candidate::from_sdp_string` expects the `candidate:...` form. Task T39 must handle a leading `a=`.
