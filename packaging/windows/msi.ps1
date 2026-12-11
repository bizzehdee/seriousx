<#
.SYNOPSIS
Makes the Windows MSI installer of SeriousX from the release build.

.DESCRIPTION
Writes target/package/seriousx-<version>-windows-x86_64.msi from
packaging/windows/seriousx.wxs with WiX Toolset 7, installed with:
  dotnet tool install --global wix --version 7.0.1
Each build accepts the WiX Toolset EULA for that run only (--acceptEula wix7),
as the owner decided on 2026-12-11 (docs/decisions/m8-packaging-tools.md).

.PARAMETER Version
The installer's version, three numbers. Defaults to the workspace's version.

.PARAMETER Force
Replaces an installer of the same name.
#>
[CmdletBinding()]
param(
    [string] $Version,
    [switch] $Force
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

. (Join-Path $PSScriptRoot 'common.ps1')

# The tool version the record names; another one is refused.
$wixVersion = '7.0.1'

$root = Get-RepositoryRoot
if (-not $Version) { $Version = Get-WorkspaceVersion $root }
if ($Version -notmatch '^\d+\.\d+\.\d+$') {
    throw "an MSI's version has three numbers; got '$Version'"
}
$binary = Get-ReleaseBinary $root

$wix = Get-Command wix -ErrorAction SilentlyContinue
if (-not $wix) {
    throw "wix is missing; run: dotnet tool install --global wix --version $wixVersion"
}
$installed = (& wix --version) -replace '\+.*$', ''
if ($installed -ne $wixVersion) {
    throw "wix $installed is installed; this script needs $wixVersion"
}

$output = Join-Path $root 'target/package'
$installer = Join-Path $output "seriousx-$Version-windows-x86_64.msi"
if ((Test-Path $installer) -and -not $Force) {
    throw "$installer exists; pass -Force to replace it"
}
New-Item -ItemType Directory -Force -Path $output | Out-Null

& wix build --acceptEula wix7 -arch x64 `
    -d "Version=$Version" `
    -d "BinaryPath=$binary" `
    -d "LicensePath=$(Join-Path $root 'LICENSE')" `
    -d "NoticePath=$(Join-Path $root 'NOTICE')" `
    -o $installer `
    (Join-Path $PSScriptRoot 'seriousx.wxs')
if ($LASTEXITCODE -ne 0) { throw "wix build failed with exit code $LASTEXITCODE" }

# WiX leaves its debug symbols beside the MSI; they are not shipped.
Remove-Item -ErrorAction SilentlyContinue ([IO.Path]::ChangeExtension($installer, '.wixpdb'))
Write-Output $installer
