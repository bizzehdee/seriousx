# Shared by the Windows packaging scripts: the repository, the workspace's
# version and the release build.

function Get-RepositoryRoot {
    (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
}

# The version of the workspace, as cargo reads it.
function Get-WorkspaceVersion([string] $Root) {
    $manifest = Join-Path $Root 'Cargo.toml'
    $metadata = cargo metadata --no-deps --format-version 1 --manifest-path $manifest |
        ConvertFrom-Json
    if ($LASTEXITCODE -ne 0) { throw 'cargo metadata failed' }
    ($metadata.packages | Where-Object name -EQ 'seriousx-app').version
}

# The binary of the release build, which must exist.
function Get-ReleaseBinary([string] $Root) {
    $binary = Join-Path $Root 'target/release/seriousx.exe'
    if (-not (Test-Path $binary)) {
        throw "$binary is missing; run: cargo build --release --locked -p seriousx-app"
    }
    $binary
}
