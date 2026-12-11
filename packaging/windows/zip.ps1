<#
.SYNOPSIS
Makes the Windows zip archive of SeriousX from the release build.

.DESCRIPTION
Writes target/package/seriousx-<version>-windows-x86_64.zip, holding one
folder, seriousx-<version>, with seriousx.exe, LICENSE and NOTICE. Run it from
any folder after `cargo build --release -p seriousx-app`.

.PARAMETER Version
The version in the archive's name. Defaults to the workspace's version.

.PARAMETER Force
Replaces an archive of the same name.
#>
[CmdletBinding()]
param(
    [string] $Version,
    [switch] $Force
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

. (Join-Path $PSScriptRoot 'common.ps1')

$root = Get-RepositoryRoot
if (-not $Version) { $Version = Get-WorkspaceVersion $root }
$binary = Get-ReleaseBinary $root

$name = "seriousx-$Version"
$output = Join-Path $root 'target/package'
$archive = Join-Path $output "$name-windows-x86_64.zip"
if ((Test-Path $archive) -and -not $Force) {
    throw "$archive exists; pass -Force to replace it"
}

# Staged in a fresh folder, so that nothing left from an earlier run is
# packed.
$stage = Join-Path $root "target/package-stage/zip"
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
$folder = New-Item -ItemType Directory -Path (Join-Path $stage $name)
Copy-Item $binary, (Join-Path $root 'LICENSE'), (Join-Path $root 'NOTICE') $folder

New-Item -ItemType Directory -Force -Path $output | Out-Null
Compress-Archive -Path $folder -DestinationPath $archive -Force
Remove-Item -Recurse -Force $stage
Write-Output $archive
