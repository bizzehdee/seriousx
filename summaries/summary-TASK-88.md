# T88: Decision record for the packaging tools

## Spec

[spec-TASK-88](../specs/spec-TASK-88.md)

## Work carried out

1. **Research.** Checked the task, `.learnings/` and `research/` first: none held packaging facts. Read the current versions and licences from crates.io, the GitHub API and the GitLab API, and archived them in `research/sources/t88-packaging-2026-12-11/`, with the extract `research/extracts/t88-packaging-tools.md` and an index row.
2. **Choice.** The owner chose: WiX 7.0.1 used directly for the MSI, knowing its maintenance fee agreement; the Flatpak packaging the binary built on the runner; PowerShell `Compress-Archive`, GNU `tar`, `cargo-deb` 3.8.0 and `cargo-generate-rpm` 0.21.1 for the others.
3. **Record.** Wrote `docs/decisions/m8-packaging-tools.md`, with what T89 to T94 must do, and noted the choice in the Packages section of `docs/features.md`.

## Deviations from the spec

- One of the archived files is a Rust source file; it is stored as `.rs.txt`, so that no tool takes it for code of the workspace.

## Verification

- No code changed. The record's facts are from the archived files.

## Not verified

- Any tool run, the glibc versions, and the Flatpak permissions: T89 to T94.

## Follow-up

- The same day the owner asked for a release workflow and for the Flatpak on Flathub, and chose Flathub's source build over the runner's binary. The record is updated, and T94, T136, T137 and T138 carry the work.
