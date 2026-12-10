# T22: Decision record for the `xbox-xcloud-player` revision

## Spec

[spec-TASK-22](../specs/spec-TASK-22.md)

## Work carried out

1. **Archive.** Nine files of `xbox-xcloud-player` at commit `a6511a64`, and two of `greenlight` at commit `ed35a59d`, with rows in `research/index.md`.
2. **Extract.** [Session requests](../research/extracts/xbox-xcloud-player-session-requests.md).
3. **Decision record.** [The reference revision](../docs/decisions/m2-reference-revision.md).
4. **Documents.** [Protocol](../docs/protocol.md) steps 1 to 4, the web token row of [Authentication](../docs/authentication.md), and tasks T23 and T26.

## Deviations from the spec

- [Authentication](../docs/authentication.md) and the phase document were also corrected. The spec named the protocol document only.

## Verification

No code changed. The extract's values were read from the archived files; each has its file and line.

Unverified: every request against the real service.

## Follow-up

- The owner's view on the licence finding and on the browser identity of the requests, both in the decision record.
