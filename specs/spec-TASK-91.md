# T91: Linux tar.gz archive

## Source

- Phase document: [Phase 9](../tasks/task_phase_9.md). Feature: [Packages](../docs/features.md#packages).
- Tool: GNU `tar` with `gzip`, on the runner ([packaging tools record](../docs/decisions/m8-packaging-tools.md)).

## Behaviour

- A script `packaging/linux/tar.sh` makes `seriousx-<version>-linux-x86_64.tar.gz` in `target/package/` from the release build `target/release/seriousx`, `LICENSE` and `NOTICE`, as T89 does for the zip.
- The archive holds one folder, `seriousx-<version>`, with the three files. The binary keeps its execute permission; the files are owned by root in the archive, with no user or group names from the build machine.
- `<version>` is the workspace's version, read with `cargo metadata`, unless given as the first argument. The build's target folder is `CARGO_TARGET_DIR` when set, else `target/`.
- The script refuses to overwrite an archive that exists unless `FORCE=1` is set.

## Units of work

1. **Script.** Write the script. Run it on a release build in WSL. Done when the archive lists exactly the folder and its three files, with the binary executable, and the unpacked binary prints the version.
2. **Documents.** The Packages status in `docs/features.md`.

## Done when

- The archive is made and checked as above.
- The workspace checks pass.
- Unverified until the owner runs it: the client starts from the unpacked folder on the Linux target machine.
