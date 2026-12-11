# T136: Release workflow

## Source

- Phase document: [Phase 9](../tasks/task_phase_9.md). Feature: [Packages](../docs/features.md#packages). The owner asked on 2026-12-11 for a workflow that a tag `release/X.Y.Z` starts, that sets the version X.Y.Z in each package, creates or updates the GitHub release, removes the packages of an earlier run from it, and attaches the new ones, all but the Flatpak.
- The packages: T89 to T93, built by the scripts in `packaging/`. The tools and their versions: [packaging tools record](../docs/decisions/m8-packaging-tools.md).
- The working rules: the automated build runs by hand only, and the release workflow is the exception the owner asked for (`docs/working-rules.md`).

## Behaviour

- `.github/workflows/release.yml` runs on a push of a tag matching `release/*`, and only then.
- **Version.** The first job takes X.Y.Z from the tag and stops the run unless it is three numbers. `packaging/set-version.sh X.Y.Z` writes it into `[workspace.package]` of `Cargo.toml` and updates the lock file's entries for the workspace's own packages, so that `--locked` builds still pass. The change is not committed.
- **Release.** The first job creates the GitHub release of the tag, titled "SeriousX X.Y.Z", with notes that GitHub generates; when the release exists, it removes every file attached to it.
- **Linux job** (`ubuntu-26.04`): Rust 1.100.1, the build packages of `docs/working-rules.md` and `dpkg-dev`, `cargo-deb` 3.8.0 and `cargo-generate-rpm` 0.21.1 installed with `cargo install --locked`, a release build, then `tar.sh`, `deb.sh` and `rpm.sh`, and the three packages uploaded to the release.
- **Windows job** (`windows-2025`): Rust 1.100.1, WiX 7.0.1 as a dotnet tool, a release build, then `zip.ps1` and `msi.ps1`, and the two packages uploaded to the release.
- **Security.** The workflow's token can write the repository's contents (releases) and nothing else. Checkout does not keep the token. `gh` gets the token only in the steps that call it. The only action is `actions/checkout`, at the commit the CI workflow pins.
- The Flatpak is not built here (T94, T137, T138).

## Units of work

1. **Version script.** `packaging/set-version.sh`. Run it on a copy of the repository in WSL. Done when it sets the version, `cargo metadata` reports it, a `--locked` command passes, and a version that is not three numbers is refused.
2. **Workflow.** Write `release.yml`. Done when it parses (`actionlint` is not installed: checked by reading against the CI workflow's conventions and the `gh` commands' help), and the steps' scripts are the ones T89 to T93 ran.
3. **Documents.** `docs/working-rules.md` and `docs/features.md`.

## Done when

- The version script is checked as above.
- Unverified until the owner pushes a tag, which starts a run that costs Actions minutes: a run of the workflow, the release it makes, and a second run on the same tag that replaces the packages.
