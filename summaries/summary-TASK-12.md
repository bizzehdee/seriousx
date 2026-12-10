# T12: Decision records from the first sign-in

## Spec

[spec-TASK-12](../specs/spec-TASK-12.md)

## Work carried out

1. **Decision record.** `docs/decisions/a1-first-sign-in.md`: the owner's live sign-in of 2026-12-10, the result for A1, and the state of A2 and A3.
2. **Risks.** `docs/risks.md` states that A1 holds and that A2 is untested, and links the record.
3. **Tracking.** Task T103 added to phase 2 for the test of A2.

## Deviations from the spec

None.

Against the task as drafted: the task asked for decision records for A1, A2 and A3 from the first sign-in. A2 has no result, because the owner chose the reference client ID for the first sign-in. T103 carries the test. A3 was settled by the desk check of T5.

## Verification

No code changed, so no build or test was run for this task.

The evidence is the command output that the owner pasted on 2026-12-10. The agent did not run the sign-in and did not see any token. The lifetimes in the record are inferred from the printed expiry times.

## Follow-up

- T103: test A2 with a self-registered client ID.
- Not yet a task: whether the Xbox requests work without the browser `User-Agent`, `Origin` and `Referer` headers. A test needs a code change that sends the requests without them, and one more live sign-in.
