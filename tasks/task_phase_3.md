# Phase 3: Signalling (M2)

## Goal

Implement the console list and the session start, up to a ready session, as described in [Protocol](../docs/protocol.md). The SDP and ICE exchange is part of [Phase 4](task_phase_4.md). This phase delivers [Console list and session start](../docs/features.md#console-list-and-session-start). Verify assumption A9 in [Risks](../docs/risks.md) when the phase starts. The owner must run the acceptance test against the real console.

## Tasks

- [x] T22: Decision record for the `xbox-xcloud-player` revision in use: its commit, and the source files that hold the console list, session start and session state logic. [Spec](../specs/spec-TASK-22.md) [Summary](../summaries/summary-TASK-22.md)
- [x] T23: Console list: request the consoles with the streaming token and return them as a list. [Spec](../specs/spec-TASK-23.md) [Summary](../summaries/summary-TASK-23.md)
- [x] T24: Session start: send the "play" request for a selected console to the xHome streaming server. [Spec](../specs/spec-TASK-24.md) [Summary](../summaries/summary-TASK-24.md)
- [x] T25: Session state: poll until the session is ready, and return the reason when the session fails or times out. [Spec](../specs/spec-TASK-25.md) [Summary](../summaries/summary-TASK-25.md)
- [x] T26: MSAL token delivery: send the MSAL token when the session state asks for it, which is before the session is ready. [Spec](../specs/spec-TASK-26.md) [Summary](../summaries/summary-TASK-26.md)
- [x] T27: `seriousx` subcommand that lists the consoles on the account. [Spec](../specs/spec-TASK-27.md) [Summary](../summaries/summary-TASK-27.md)
- [x] T28: `seriousx` subcommand that starts a session on a console and reports when the session is ready. [Spec](../specs/spec-TASK-28.md) [Summary](../summaries/summary-TASK-28.md)
- [ ] T29: Recorded console list and session responses with every token removed, as fixtures for the `signalling` tests. Needs the owner.
- [x] T30: Decision record for assumption A9: whether the session start wakes a console that is in Sleep mode. Needs the owner. [Spec](../specs/spec-TASK-30.md) [Summary](../summaries/summary-TASK-30.md)
- [x] T31: Acceptance run: the subcommands list the owner's console and report a ready session. Needs the owner. [Spec](../specs/spec-TASK-31.md) [Summary](../summaries/summary-TASK-31.md)

## Done when

- The command-line tool lists the owner's console and reports a ready session.

## Open questions

None.

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-12-10 | Changed | T30 is done: A9 holds for a console in Sleep. |
| 2026-12-10 | Changed | T31 is done: the owner's run listed the console and reported a ready session. |
| 2026-12-10 | Changed | T28 is done. The subcommand also stops the session. |
| 2026-12-10 | Changed | T27 is done. |
| 2026-12-10 | Changed | T26 is done. |
| 2026-12-10 | Changed | T25 is done. |
| 2026-12-10 | Changed | T24 is done. |
| 2026-12-10 | Changed | T23 is done. |
| 2026-12-10 | Changed | T23 uses the streaming token, and T26 names the order, as the reference does. See [the reference revision](../docs/decisions/m2-reference-revision.md). |
| 2026-12-10 | Changed | Tasks T22 to T31 drafted. The phase ends at a ready session; the SDP and ICE exchange moved to phase 4, as the owner decided. |
| 2026-12-10 | Created | Goal and done conditions from milestone M2 of the owner's handover. |
