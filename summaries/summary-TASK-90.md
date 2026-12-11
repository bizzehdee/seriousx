# T90: Windows MSI installer

## Spec

[spec-TASK-90](../specs/spec-TASK-90.md)

## Work carried out

1. **Installer.** `packaging/windows/seriousx.wxs`: a per-machine package with a fixed upgrade code, a major upgrade that refuses a downgrade with a message, an embedded cabinet, the three files in `Program Files\SeriousX`, and a Start menu shortcut. `packaging/windows/msi.ps1` checks the version (three numbers) and the WiX version (7.0.1), runs `wix build --acceptEula wix7 -arch x64` with the version and the paths as preprocessor variables, and removes the `.wixpdb` that WiX writes beside the MSI.
2. **Tool.** WiX 7.0.1 installed on the Windows target machine with `dotnet tool install --global wix --version 7.0.1`. The owner accepted the WiX Toolset's EULA, stating that no maintenance fee is due; `--acceptEula wix7` accepts it for each run only, with no acceptance file. The tool's own help confirms the EULA ID `wix7`.
3. **Documents.** The Packages status in `docs/features.md`.

## Deviations from the spec

- The spec said WiX's validation runs as part of the build. It does not in WiX 7: `wix msi validate` runs it, and the check used it. Its first run reported ICE38, ICE43 and ICE57 errors and an ICE69 warning on the Start menu shortcut. The shortcut's component now keeps its key path under HKCU, as those checks require for a shortcut in a folder that can be per user, and the shortcut's target names the install folder in place of the file's ID.

## Verification

- On the Windows target machine, 2026-12-11, on a release build: the script built `target/package/seriousx-0.1.0-windows-x86_64.msi` (8.6 MB) with no warning. `wix msi validate` passes with no error and no warning. `wix msi decompile` shows the name, manufacturer, version 0.1.0, the upgrade code, the three files with their names in `SeriousX` under `ProgramFiles64Folder`, the shortcut `SeriousX` in `ProgramMenuFolder` with its target and working folder, and the major upgrade with its message.

## Not verified

- The owner's checks, as an install needs administrator rights: the install, the Start menu shortcut, the client started from it, an upgrade by a newer MSI, a refused downgrade, and the uninstall.
- `seriousx.exe` is a console program, so a start from the Start menu also opens a console window. Not changed here: it is the binary's behaviour, not the installer's.

## Follow-up

- Whether the Start menu shortcut should start the client without a console window: the owner's choice.
