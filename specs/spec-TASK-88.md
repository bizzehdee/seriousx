# T88: Decision record for the packaging tools

## Source

- Phase document: [Phase 9](../tasks/task_phase_9.md).
- Feature served: [Packages](../docs/features.md#packages): on Windows an MSI installer and a zip archive; on Linux a Flatpak package, a deb package, an rpm package and a `tar.gz` archive. T89 to T94 build them.

## Scope

In scope:

- For each of the six formats, the candidate tools, from their current official sources: the current version, the licence, its maintenance, whether it runs on the CI runners (`ubuntu-26.04`, `windows`), and what it needs from the build.
- What each package must carry: the binary `seriousx`, `LICENSE` and `NOTICE`; for the installers, what the system needs to run the client (on Linux the ALSA and udev libraries, a Vulkan driver, and a Secret Service for the stored sign-in).
- For Flatpak, the runtime and the permissions the client needs: the GPU, sound, the network, controllers, and the Secret Service.
- The owner's choice where more than one tool fits. Each choice that adds a tool to the build is the owner's, as a dependency is.
- The sources archived under `research/sources/` and indexed, and the record in `docs/decisions/m8-packaging-tools.md`.

Out of scope:

- Building any package (T89 to T94).
- Signing the packages, and publishing them to a store or a repository: not asked for.
- Changes to the CI workflow.

## Units of work

1. **Research.** Read each candidate's current source and archive the facts. Done when each format has its candidates with version and licence.
2. **Choice.** Put the candidates to the owner. Done when the owner has chosen a tool for each format.
3. **Record.** Write the record with each choice, its version, its licence, the reason, and what T89 to T94 must do. Done when the record covers all six formats.

## Done when

- `docs/decisions/m8-packaging-tools.md` names a tool, a version and a licence for each of the six formats, as the owner chose.
- Each source is archived and indexed in `research/`.
