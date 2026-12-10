# T12: Decision records from the first sign-in

## Source

- Phase document: [Phase 2](../tasks/task_phase_2.md).
- Assumptions A1, A2 and A3 in [Risks](../docs/risks.md). Working rule 3 in [Working rules](../docs/working-rules.md): one short file per result in `docs/decisions/`.
- Evidence: the output of `seriousx sign-in`, run by the owner on 2026-12-10 and pasted into the session.

## Scope

In scope:

- A decision record for the first live sign-in: the result for A1, the state of A2, and the state of A3.
- The matching notes in `docs/risks.md`.

Out of scope:

- A sign-in with a self-registered client ID. The owner decided on 2026-12-10 to use the reference client ID for now, so A2 stays untested.
- Any code change.
- Recorded responses as test fixtures (T13).

## Units of work

1. **Decision record.** Add `docs/decisions/a1-first-sign-in.md`. It states what was run, what the output showed, what the output does not show, and the result for each of A1, A2 and A3. It holds no token, no sign-in code and no client ID value.
2. **Risks.** In `docs/risks.md`, state that A1 is verified and link the record. State that A2 is untested and why.
3. **Tracking.** Add a task to phase 2 for the test of A2, because the phase otherwise has no task that verifies it.

## Done when

- The record exists and every statement in it is either in the owner's output or marked as inferred or unverified.
- `docs/risks.md` links the record.
