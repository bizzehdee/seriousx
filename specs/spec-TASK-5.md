# T5: Decision record for the current `xal` release

## Source

- Phase document: [Phase 2](../tasks/task_phase_2.md).
- Features served: [Sign-in and sign-out](../docs/features.md#sign-in-and-sign-out). The task is the desk check for assumption A3 in [Risks](../docs/risks.md).

## Scope

In scope:

- The `xal` release on crates.io on 2026-12-10: version, licence, maintenance state, dependency tree and known advisories.
- The steps of the sign-in token chain that `xal` covers, compared with the chain that `xal-node` performs for the device code flow.
- An archive of the `xal-node` source files that the comparison rests on, and an extract of the requests they make.

Out of scope:

- Any live request to a Microsoft or Xbox service. The live check of A1 to A3 is T12.
- Adding `xal` or any other dependency to the workspace.
- The choice between using `xal` and porting the requests. The record states the facts and the options; the owner decides.

## Units of work

1. **Research archive.** Save the `xal-node` source files that hold the device code flow, the token classes and the licence, at one named commit, under `research/sources/`. Save the advisory query result for the `xal` dependency tree. Add `research/index.md` with one entry per source: what it is, its version or retrieval date, its path and its origin. Done when every archived file is listed in the index.

2. **Extract.** Add `research/extracts/xal-node-sign-in-requests.md`. For each request of the device code sign-in chain it states the method, URL, headers, body and the response fields that the reference reads. Done when a reader can write each request without opening the archived source.

3. **Decision record.** Add `docs/decisions/a3-xal-desk-check.md`. It states the version, licence and maintenance state of `xal`, a table of the chain steps with whether `xal` covers each one, the size of the dependency tree, the advisories found, and the options for the owner. Done when the file exists with that content and every claim names its evidence.

## Done when

- `docs/decisions/a3-xal-desk-check.md` answers, for each step of the reference chain, whether `xal` 0.1.3 covers it.
- `research/index.md` lists every file under `research/sources/`.
