#!/usr/bin/env bash
# Makes the Linux deb package of SeriousX from the release build, with
# cargo-deb: target/package/seriousx_<version>-1_amd64.deb. The package's
# metadata is in crates/app/Cargo.toml.
#
# Usage: packaging/linux/deb.sh [version]
# The version defaults to the workspace's.
set -euo pipefail

source "$(dirname "${BASH_SOURCE[0]}")/common.sh"

version="${1:-$(workspace_version)}"
[ -n "$version" ] || { echo "no version found" >&2; exit 1; }
release_binary >/dev/null

mkdir -p "$root/target/package"
cd "$root"
cargo deb --package seriousx-app --no-build --locked \
    --deb-version "$version-1" \
    --output "$root/target/package/seriousx_${version}-1_amd64.deb"
