# M7: Writing the configuration file

Task T111 in [Phase 8](https://github.com/bizzehdee/seriousx/milestone/8). Checked on 2026-12-10, before the dependency was added.

## The question

The settings window stores the client's options in `seriousx.toml`, which the user also edits by hand. The workspace's `toml` 1.2.3 is built to read only. How does the client write the file?

## Candidates

| Candidate | Comments and layout | New packages |
|---|---|---|
| `toml_edit`, editing the document in place | Kept; only the keys the window sets change | None: `toml_edit` 0.25.21 is in the lock file already, through `proc-macro-crate` 3.5.0 of `zbus_macros` |
| `toml` with its `display` feature, writing the whole configuration | Lost at each save | None |
| A separate file of the client's own | The user's file is never written | None |

The owner chose `toml_edit` on 2026-12-10, subject to this check, and approved it after it.

## The crate

| Fact | Value | Evidence |
|---|---|---|
| Version | `0.25.21+spec-1.1.0`, pinned `=0.25.21` | `Cargo.lock` |
| Licence | MIT OR Apache-2.0 | its `Cargo.toml` |
| Repository | `toml-rs/toml`, not archived, last pushed 2026-12-01 | GitHub API |
| Features | `parse` and `display`, without the defaults' others | its `Cargo.toml` |
| `unsafe` | None in `src/` | `grep` of the source |
| Packages it adds to the lock file | None. The lock gains two links: `seriousx-app` to `toml_edit`, and `toml_edit` to `toml_writer`, which `toml` already uses | `diff` of `Cargo.lock` |

## Advisories

The [OSV query](../../research/sources/osv-t111-toml-edit-tree-2026-12-10.json) for `toml_edit` 0.25.21 and the packages it uses (`toml_parser` 1.1.7, `toml_writer` 1.2.0, `toml_datetime` 1.1.3, `winnow` 1.0.5, `indexmap` 2.14.2) found no advisory.
