# T92: Linux deb package

## Spec

[spec-TASK-92](../specs/spec-TASK-92.md)

## Work carried out

1. **Package.** `[package.metadata.deb]` in `crates/app/Cargo.toml`, and `packaging/linux/deb.sh`, which runs `cargo deb --package seriousx-app --no-build --locked` with the version and the output name. The app's `description`, which `cargo-deb` uses as the package's summary, now reads "SeriousX: a native Xbox Remote Play client." in place of the crate's internal description.
2. **Documents.** The Packages status in `docs/features.md`.

## Deviations from the spec

- The app's `description` changed, as above; the spec did not name it.

## Verification

- In WSL (Ubuntu, glibc 2.39), 2026-12-11, on a release build: `dpkg-deb --info` shows `Package: seriousx`, `Version: 0.1.0-1`, `Section: games`, the maintainer the owner chose, `Depends: libasound2t64 (>= 1.1.0), libc6 (>= 2.39), libstdc++6 (>= 5), libudev1 (>= 183)` and the two `Recommends`. `dpkg-deb --contents` lists `/usr/bin/seriousx` (`-rwxr-xr-x`) and `LICENSE`, `NOTICE` and the generated `copyright` in `/usr/share/doc/seriousx/` (`-rw-r--r--`). The extracted binary printed `seriousx 0.1.0`.

## Not verified

- An install with `apt` and the client started from it on the Linux target machine: the owner's check.
- The dependencies of a build on the `ubuntu-26.04` runner, which follow that system's library versions: `libasound2t64` exists on Debian 13 and Ubuntu 24.04 and later only, and `libc6` will need the runner's glibc or newer.

## Follow-up

None.
