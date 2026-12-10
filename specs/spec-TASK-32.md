# T32: Decision record for the current `str0m` release

## Source

- Phase document: [Phase 4](../tasks/task_phase_4.md).
- Assumptions A4 and A5 in [Risks](../docs/risks.md).
- The stack choice in [Stack](../docs/stack.md): the transport is `str0m`, behind a trait.

## Scope

In scope:

- A decision record with the current `str0m` release: version, licence, maintenance state, advisories, and the size of its dependency tree for each crypto backend it offers.
- What the release offers for a data channel with a chosen ID and protocol string, for NACK and for RTX, read from the release's own source.
- The result of the desk check for A4 and A5, and what only a console can show.
- The matching notes in `docs/risks.md`.

Out of scope:

- Adding `str0m` to the workspace. The owner approves a dependency first.
- Any code. Any request to the console.

## Done when

- The record exists, and every statement in it names its evidence or is marked unverified.
- The advisory query is archived and indexed in `research/`.
