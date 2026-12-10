# T113: Decision record for the name of a title

## Spec

[spec-TASK-113](../specs/spec-TASK-113.md)

## Work carried out

1. **Sources.** The task, `.learnings/` and `research/` held no answer: the archived references only switch on the message's target. On GitHub, a code search of the references for `titleinfo`, then `greenlight`'s title manager and message handler at `ed35a59d`, and `xbox-webapi-python`'s TitleHub provider, models, test and recorded answer at `672f34f2`. Archived in `research/sources/greenlight-ed35a59d/` and `research/sources/xbox-webapi-python-672f34f2/`, indexed, with the extract `research/extracts/title-name-sources.md`.
2. **Record.** [`docs/decisions/m7-title-name.md`](../docs/decisions/m7-title-name.md): no reference names the running title; four ways to get a name; the recommendation; the owner's decision, TitleHub by title ID with the request by package name as a fallback and the title ID meanwhile.
3. **Documents.** `docs/references.md` gains `xbox-webapi-python`; the phase document's open question is closed; each with a revision row.

## Deviations from the spec

- `research/index.md` had a blank line inside its table, which cut the rows after it out of the table; the line is removed.
- `plan.md` is unchanged: its index names the `docs/decisions/` folder as a whole.
- The spec's code search of `xcloud-rs` and `stratix` used GitHub's code search, which covers the default branch only.

## Verification

- No code changed. `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo test --workspace --locked` pass, with 513 passed, 0 failed, 4 ignored.
- No request was made to TitleHub or the Game Pass catalog. That TitleHub answers this client's token is unverified until T114 runs it.

## Follow-up

- T114 builds the decision.
