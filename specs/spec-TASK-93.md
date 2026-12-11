# T93: Linux rpm package

## Source

- Phase document: [Phase 9](../tasks/task_phase_9.md). Feature: [Packages](../docs/features.md#packages).
- Tool: `cargo-generate-rpm` 0.21.1 ([packaging tools record](../docs/decisions/m8-packaging-tools.md)). Its README of that version is archived in `research/sources/t88-packaging-2026-12-11/`.

## Behaviour

- The package's metadata is in `crates/app/Cargo.toml`, under `[package.metadata.generate-rpm]`. The package is named `seriousx`, with the project's address as its URL; `cargo-generate-rpm` 0.21.1 has no packager field, so the rpm names no packager.
- It installs `/usr/bin/seriousx`, `LICENSE` in `/usr/share/licenses/seriousx/` and `NOTICE` in `/usr/share/doc/seriousx/`.
- It declares its run-time libraries by their sonames, found with `ldd` (`--auto-req builtin` on Ubuntu, which has no `find-requires`), and recommends `mesa-vulkan-drivers`.
- A script `packaging/linux/rpm.sh` makes `seriousx-<version>-1.x86_64.rpm` in `target/package/` from the existing release build, without building again. The version is the workspace's, or the script's first argument. It honours `CARGO_TARGET_DIR`.

## Units of work

1. **Package.** Write the metadata and the script. Run it on a release build in WSL. Done when `rpm -qip`, `rpm -qlp` and `rpm -qp --requires` show the fields, the three files and the requirements, where `rpm` can be installed for the check; otherwise `rpm2cpio` or `bsdtar` lists the files.
2. **Documents.** The Packages status in `docs/features.md`.

## Done when

- The package is made and checked as above.
- The workspace checks pass on Windows and on Linux.
- Unverified until the owner runs it: an install on the Linux target machine, and the client started from it.
