# T22: Decision record for the `xbox-xcloud-player` revision

## Source

- Phase document: [Phase 3](../tasks/task_phase_3.md).
- [Protocol](../docs/protocol.md): the code of `xbox-xcloud-player` is the source of truth for signalling.
- Checked before the download: the phase document, `.learnings/` and `research/` held no copy of this source.

## Scope

In scope:

- The commit of `xbox-xcloud-player` that phase 3 ports from, its licence, and the files that hold the console list, session start, session state and MSAL delivery.
- An archive of those files, an index row, and an extract of the requests.
- The part of `greenlight` that shows what a failed session returns, because the reference does not read it.
- Corrections to [Protocol](../docs/protocol.md) where the reference differs from it.

Out of scope:

- The SDP and ICE exchange, keepalive, data channels and input packets (phase 4 and later). The archived files hold them; the extract does not cover them.

## Units of work

1. **Archive.** `research/sources/xbox-xcloud-player-a6511a64/` and `research/sources/greenlight-ed35a59d/`, with rows in `research/index.md`.
2. **Extract.** `research/extracts/xbox-xcloud-player-session-requests.md`: each request of phase 3 with its method, path, headers, body and response, and the line it comes from.
3. **Decision record.** `docs/decisions/m2-reference-revision.md`: the commit, the licence finding, the files, and the differences from the plan.
4. **Protocol document.** Correct step 1 of the session flow and the order of steps 3 and 4.

## Done when

- The decision record names the commit, the licence evidence and the source file of each request.
- Every value in the extract has a file and line in the archive.
