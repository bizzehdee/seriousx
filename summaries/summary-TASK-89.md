# T89: Windows zip archive

## Spec

[spec-TASK-89](../specs/spec-TASK-89.md)

## Work carried out

1. **Script.** `packaging/windows/zip.ps1`, with `packaging/windows/common.ps1` for the repository root, the workspace's version (from `cargo metadata`) and the release binary. It stages the three files in `target/package-stage/zip/`, packs them with `Compress-Archive`, and refuses to replace an archive without `-Force`.
2. **Release profile.** `[profile.release] strip = true` in the workspace manifest, so that every package ships the same binary without symbols.
3. **Documents.** The `packaging/` folder in `docs/architecture.md`'s layout; the Packages status in `docs/features.md`.

## Deviations from the spec

- The spec did not name the release profile's `strip`. It was added here, as the first package task, so that all five packages ship a stripped binary; `cargo-deb` would strip by itself and `cargo-generate-rpm` would not.

## Verification

- On the Windows target machine, 2026-12-11: `cargo build --release --locked -p seriousx-app`, then the script made `target/package/seriousx-0.1.0-windows-x86_64.zip`, which lists `seriousx-0.1.0/LICENSE`, `seriousx-0.1.0/NOTICE` and `seriousx-0.1.0/seriousx.exe` (26,242,560 bytes) and nothing else. `seriousx.exe --version` from the unpacked folder printed `seriousx 0.1.0`. A second run without `-Force` stopped with "exists; pass -Force to replace it".
- The workspace checks: see the commit of T93, which runs them for the package tasks together.

## Not verified

- The client started from the unpacked folder on a machine with no build: the owner's check.

## Follow-up

None.
