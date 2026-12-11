# T91: Linux tar.gz archive

## Spec

[spec-TASK-91](../specs/spec-TASK-91.md)

## Work carried out

1. **Script.** `packaging/linux/tar.sh`, with `packaging/linux/common.sh` for the repository root, the target folder (`CARGO_TARGET_DIR` or `target/`), the workspace's version and the release binary. It stages the three files in a temporary folder, sets their modes with `install`, and packs them with `tar --owner=0 --group=0 --numeric-owner --sort=name`.
2. **Documents.** The Packages status in `docs/features.md`.

## Deviations from the spec

- The spec did not say where the files are staged. The first run staged them under `target/`, which in WSL is on the Windows drive: every file came out `rwxrwxrwx`. The script now stages in `mktemp -d`, on the Linux file system, and removes it on exit.

## Verification

- In WSL (Ubuntu, glibc 2.39), 2026-12-11, on a release build: the archive lists `seriousx-0.1.0/` (`drwxr-xr-x`), `LICENSE` and `NOTICE` (`-rw-r--r--`) and `seriousx` (`-rwxr-xr-x`, 29,973,720 bytes), all owned by 0/0. The unpacked binary printed `seriousx 0.1.0`. A second run without `FORCE=1` stopped with "exists; set FORCE=1 to replace it".

## Not verified

- The client started from the unpacked folder on the Linux target machine: the owner's check.

## Follow-up

None.
