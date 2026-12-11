# T132: Decision record for the stream resolution

## Spec

[spec-TASK-132](../specs/spec-TASK-132.md)

## Work carried out

1. **Record.** Read `xbox-xcloud-player` (stored, commit `a6511a6`) and `greenlight` at its current commit, `ed35a59`, the one already stored; archived the three `greenlight` files that hold its resolution setting, with an index row. Compared what this client sends with the size the console sent in T57 and T63. Wrote `docs/decisions/m9-stream-resolution.md`.
2. **Owner's decision.** On 2026-12-11 the owner chose to build T133 with the two levels the record finds: the console's own size, and 720p.

## Deviations from the spec

None.

## Verification

- The record's facts are from the archived sources, the client's code and the summaries of T57 and T63.

## Not verified

- What reporting `android` gives the owner's console, and whether it changes anything else: T133's live check.

## Follow-up

- T133, as the owner chose.
