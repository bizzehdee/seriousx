# T89: Windows zip archive

## Source

- Phase document: [Phase 9](../tasks/task_phase_9.md). Feature: [Packages](../docs/features.md#packages).
- Tool: PowerShell `Compress-Archive`, built into Windows ([packaging tools record](../docs/decisions/m8-packaging-tools.md)).

## Behaviour

- A script `packaging/windows/zip.ps1` makes `seriousx-<version>-windows-x86_64.zip` in `target/package/` from the release build `target/release/seriousx.exe`, `LICENSE` and `NOTICE`.
- The archive holds one folder, `seriousx-<version>`, with the three files, so that it unpacks into a folder of its own.
- `<version>` is the workspace's version, read with `cargo metadata`, unless the script is given `-Version`. The release workflow (T136) sets the workspace's version from the tag first, so both give the same.
- The script stops with an error when the binary is missing, and never overwrites an archive that exists unless given `-Force`.
- A new top-level folder `packaging/` holds the packaging files of all six formats, one subfolder per system; `docs/architecture.md`'s layout names it.

## Units of work

1. **Script.** Write the script. Run it on a release build. Done when the archive holds exactly the folder and its three files, and `seriousx.exe --version` from the unpacked folder prints the version.
2. **Documents.** `docs/architecture.md`'s layout; `docs/features.md`'s Packages status, with revision rows.

## Done when

- The archive is made and checked as above on the Windows target machine.
- The workspace checks pass.
- Unverified until the owner runs it: the client starts from the unpacked folder on a machine without a build.
