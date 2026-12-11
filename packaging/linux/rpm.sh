#!/usr/bin/env bash
# Makes the Linux rpm package of SeriousX from the release build, with
# cargo-generate-rpm: target/package/seriousx-<version>-1.x86_64.rpm. The
# package's metadata is in crates/app/Cargo.toml.
#
# Usage: packaging/linux/rpm.sh [version]
# The version defaults to the workspace's.
set -euo pipefail

source "$(dirname "${BASH_SOURCE[0]}")/common.sh"

version="${1:-$(workspace_version)}"
[ -n "$version" ] || { echo "no version found" >&2; exit 1; }
release_binary >/dev/null

mkdir -p "$root/target/package"
cd "$root"
# The requirements are the binary's libraries by soname, found with ldd, so
# that they hold on any rpm system.
cargo generate-rpm --package crates/app --target-dir "$target" \
    --auto-req builtin \
    --set-metadata "version = \"$version\"" \
    --output "$root/target/package/seriousx-${version}-1.x86_64.rpm"
