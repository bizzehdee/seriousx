# T113: Decision record for the name of a title

## Source

- Phase document: [Phase 8](../tasks/task_phase_8.md): the `/streaming/properties/titleinfo` message carries a title ID and an application ID and no name, so the record states where the reference projects get the name from. T114 shows the name in the window title.
- Open question of the phase: a request to a Microsoft service that the client does not use yet needs the owner's decision.
- What the message holds: [the console's messages](../docs/decisions/m3-console-messages.md#2-streamingpropertiestitleinfo).

## Units of work

1. **Sources.** Check, in order, the task, `.learnings/` and `research/`, then the reference projects of [References](../docs/references.md) on GitHub, at fixed commits, for where they turn a title ID or an application ID into a name; then the open-source projects that call Xbox Live's title service. Archive what answers the question in `research/sources/`, with its commit in the name, index it in `research/index.md`, and write an extract in `research/extracts/`. No request is made to a Microsoft service.
2. **Record.** `docs/decisions/m7-title-name.md`: what the references do; each way to get a name (the request, its token, what it sends, which titles it covers, what is unverified); a recommendation; and the decision for the owner. Done when it is written and the owner has decided, or has chosen to leave the decision for T114.
3. **Documents.** `plan.md`'s index if the record needs a row; the phase document's open question on the name's source updated with the decision, with a revision row.

## Done when

- The record, the archived sources, the index rows and the extract are in the change.
- The owner's decision is recorded, or the record says that it is open.
- No code changes; the workspace checks still pass.
- T113 is ticked.
