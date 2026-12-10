# T5: Decision record for the current `xal` release

## Spec

[spec-TASK-5](../specs/spec-TASK-5.md)

## Work carried out

1. **Research archive.** Saved twelve `xal-node` files at commit `c59ae43b` under `research/sources/xal-node-c59ae43b/`, and the OSV query result as `research/sources/osv-xal-0.1.3-tree-2026-12-10.json`. Added `research/index.md`.
2. **Extract.** Added `research/extracts/xal-node-sign-in-requests.md` with the seven requests of the device code chain.
3. **Decision record.** Added `docs/decisions/a3-xal-desk-check.md`.

No test added: the task records research.

## Deviations from the spec

- The spec left the choice between `xal` and own requests out of scope. The owner made that choice during the task, so the record also holds the decision (no `xal`), and the same change updates `docs/stack.md`, `docs/authentication.md`, `docs/risks.md` and task T9 to match.
- `docs/stack.md` also gains the crates the owner approved in the same answer: `serde`, `serde_json`, `thiserror`, `toml`, `clap`, `tracing`, `tracing-subscriber` and `wiremock`.

## Verification

- Observed: `cargo info xal` reports 0.1.3 with the MIT licence. The crates.io API reports its publish date as 2024-12-15.
- Observed: `cargo tree` on a project with only `xal` 0.1.3 lists 160 crates, including `reqwest` 0.11.27, `h2` 0.3.27 and `rustls` 0.21.12.
- Observed: the OSV query returns the advisories in the record for `h2` 0.3.27, `rustls` 0.21.12 and `chrono` 0.4.45, and none for `xal`.
- Observed by reading the `xal` 0.1.3 source: the OAuth URLs are constants on `login.live.com`, and `get_user_token` and `get_xsts_token` match the reference requests.
- Unverified: whether `xal` reaches the code that each advisory affects. Whether the reference client ID works on `login.live.com`.

## Follow-up

None.
