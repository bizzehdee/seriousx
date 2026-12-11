# T136: Release workflow

## Spec

[spec-TASK-136](../specs/spec-TASK-136.md)

## Work carried out

1. **Version script.** `packaging/set-version.sh X.Y.Z` refuses anything but three numbers, writes the version under `[workspace.package]` in `Cargo.toml`, and runs `cargo update --workspace`, which changes only the lock file's entries for the workspace's own packages.
2. **Workflow.** `.github/workflows/release.yml`, on a push of a tag `release/*`:
   - `release` (`ubuntu-26.04`) reads X.Y.Z from the tag and stops the run unless it is three numbers; it creates the tag's release with `gh release create --verify-tag --title "SeriousX X.Y.Z" --generate-notes`, or, when the release exists, deletes each of its files with `gh release delete-asset`.
   - `linux` (`ubuntu-26.04`) and `windows` (`windows-2025`) each check out without keeping the token, install Rust 1.100.1 and the packaging tools at their pinned versions, set the version, build the release binary, run the scripts of T89 to T93, and attach their packages with `gh release upload --clobber`.
   - The token can write repository contents only; `gh` gets it only in its own steps; the only action is `actions/checkout`, at the CI workflow's pinned commit. Runs of the same tag queue rather than overlap.
3. **Documents.** The Packages status in `docs/features.md`. The two FireGiant pages read for the WiX EULA are archived with the T88 sources and named in the research index.

## Deviations from the spec

None.

## Verification

- `packaging/set-version.sh` on a clone of the repository in WSL, 2026-12-11: `1.2` was refused with exit code 1; `1.2.3` changed `Cargo.toml`'s version and 11 `version` lines of `Cargo.lock`, those of the workspace's packages and nothing else; `cargo metadata --locked` reported `seriousx-app` 1.2.3, and `cargo tree --locked -p seriousx-app` passed.
- `release.yml` parses as YAML (Python's `yaml` in WSL): the trigger is a push of tags `release/*`, and the three jobs have the steps above. The `gh` options used were checked against `gh` 2.106.1's help. `actionlint` was not run: it is not installed.
- Each packaging step runs the script that T89 to T93 ran and checked.

## Not verified

- A run of the workflow: it starts only on a pushed tag, which the owner pushes, and costs Actions minutes. To check: push `release/0.1.0`, see the release with five packages, then push the tag again (`git push --force origin release/0.1.0` after moving it) and see the five replaced.
- The `ubuntu-26.04` and `windows-2025` runners' tools beyond those the workflow installs: `gh`, `perl`, the .NET SDK, and `bash` on Windows.

## Follow-up

None.
