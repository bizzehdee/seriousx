# T93: Linux rpm package

## Spec

[spec-TASK-93](../specs/spec-TASK-93.md)

## Work carried out

1. **Package.** `[package.metadata.generate-rpm]` in `crates/app/Cargo.toml`, and `packaging/linux/rpm.sh`, which runs `cargo generate-rpm --package crates/app --auto-req builtin` with the target folder, the version and the output name. `require-sh = false`, as the package has no install scripts.
2. **Documents.** The Packages status in `docs/features.md`; the research index row names the two tools' READMEs, archived for T92 and T93.

## Deviations from the spec

- `require-sh = false` was added after the first package required `/bin/sh` with no script to run.
- The spec named running the extracted binary. WSL has no `cpio` to unpack the rpm's payload, so it was not run; the binary is the release build that the `tar.gz` and deb checks ran.

## Verification

- In WSL (Ubuntu, glibc 2.39), 2026-12-11, with `rpm` installed by the owner: `rpm -qip` shows `seriousx` 0.1.0, release 1, `x86_64`, licence `GPL-3.0-or-later`, the project's URL and the summary. `rpm -qlvp` lists `/usr/bin/seriousx` (`-rwxr-xr-x`), `/usr/share/doc/seriousx/NOTICE` and `/usr/share/licenses/seriousx/LICENSE` (`-rw-r--r--`), owned by root; `rpm -qdp` lists the last two as documents. `rpm -qp --requires` lists the binary's libraries by soname (glibc up to `GLIBC_2.39`, `libasound.so.2`, `libudev.so.1`, `libstdc++.so.6`, `libgcc_s.so.1`, `libm.so.6`, `libcap.so.2`) and the `rpmlib` features, and after the change no `/bin/sh`. `rpm -qp --recommends` lists `mesa-vulkan-drivers`.
- The workspace checks, run for T89 to T93 together: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --workspace --all-targets --locked` and `cargo test --workspace --locked` pass on Windows (575 tests) and in WSL (602 tests), none failed.

## Not verified

- An install with `dnf` and the client started from it on Fedora or another rpm system: the owner's check.
- Which Fedora releases a build on the `ubuntu-26.04` runner allows: it requires the runner's glibc symbol versions or newer.

## Follow-up

None.
