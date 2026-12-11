# T92: Linux deb package

## Source

- Phase document: [Phase 9](../tasks/task_phase_9.md). Feature: [Packages](../docs/features.md#packages).
- Tool: `cargo-deb` 3.8.0 ([packaging tools record](../docs/decisions/m8-packaging-tools.md)). Its README of that version is archived in `research/sources/t88-packaging-2026-12-11/`.

## Behaviour

- The package's metadata is in `crates/app/Cargo.toml`, under `[package.metadata.deb]`. The package is named `seriousx`, with the maintainer the owner chose: "SeriousX <https://github.com/bizzehdee/seriousx>".
- It installs `/usr/bin/seriousx`, and `LICENSE` and `NOTICE` in `/usr/share/doc/seriousx/`.
- It declares its run-time libraries from the binary with `$auto` (`dpkg-shlibdeps`: glibc, the ALSA and udev libraries), and recommends a Vulkan driver (`mesa-vulkan-drivers | vulkan-icd`) and a Secret Service (`gnome-keyring | kwalletmanager | keepassxc`).
- A script `packaging/linux/deb.sh` makes `seriousx_<version>-1_amd64.deb` in `target/package/` from the existing release build, without building again. The version is the workspace's, or the script's first argument. It honours `CARGO_TARGET_DIR`.

## Units of work

1. **Package.** Write the metadata and the script. Run it on a release build in WSL. Done when `dpkg-deb --info` and `dpkg-deb --contents` show the fields and the three files; the binary from `dpkg-deb --extract` prints the version.
2. **Documents.** The Packages status in `docs/features.md`.

## Done when

- The package is made and checked as above.
- The workspace checks pass on Windows and on Linux.
- Unverified until the owner runs it: an install on the Linux target machine, and the client started from it.
