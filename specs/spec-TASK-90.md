# T90: Windows MSI installer

## Source

- Phase document: [Phase 9](../tasks/task_phase_9.md). Feature: [Packages](../docs/features.md#packages).
- Tool: WiX Toolset 7.0.1, installed with `dotnet tool install --global wix --version 7.0.1` ([packaging tools record](../docs/decisions/m8-packaging-tools.md)). The owner accepted the WiX Toolset's Open Source Maintenance Fee EULA on 2026-12-11, stating that no fee is due; each build passes `--acceptEula wix7`, which accepts it for that run only.

## Behaviour

- `packaging/windows/seriousx.wxs` describes the installer: a per-machine install of `seriousx.exe`, `LICENSE` and `NOTICE` into `Program Files\SeriousX`, and a Start menu shortcut named SeriousX. Its upgrade code is fixed, so that a newer MSI replaces an older one; installing an older MSI over a newer one stops with a message. The cabinet is inside the MSI.
- `packaging/windows/msi.ps1` builds `seriousx-<version>-windows-x86_64.msi` in `target/package/` from the release build, with `wix build -arch x64`, the version and the file paths as preprocessor variables. The version is the workspace's, or `-Version`; an MSI's version has three numbers, which a tag `release/X.Y.Z` gives. It refuses to replace an MSI without `-Force`, as T89's script does.
- No WiX extension or custom action is used: no UI dialog, so the install runs with the basic progress UI.

## Units of work

1. **Installer.** Write the `.wxs` and the script. Build the MSI; WiX's validation runs as part of the build. Done when the build has no error and no warning, and the MSI's tables show the files, the shortcut and the upgrade.
2. **Documents.** The Packages status in `docs/features.md`.

## Done when

- The MSI is built and checked as above on the Windows target machine.
- Unverified until the owner runs it, as an install needs administrator rights: the install, the Start menu shortcut, the client started from it, an upgrade, and the uninstall.
