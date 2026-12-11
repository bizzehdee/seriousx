#!/usr/bin/env bash
# Sets the workspace's version, which every package takes, and the lock
# file's entries for the workspace's own packages, so that builds with
# --locked still pass. The release workflow runs it with the X.Y.Z of a tag
# release/X.Y.Z; the change is not meant to be committed.
#
# Usage: packaging/set-version.sh X.Y.Z
set -euo pipefail

version="${1:-}"
if [[ ! "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
    echo "the version must be three numbers, X.Y.Z; got '$version'" >&2
    exit 1
fi

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
manifest="$root/Cargo.toml"

# Only the version line right after [workspace.package] changes.
VERSION="$version" perl -0pi -e '
    s/(\[workspace\.package\]\r?\nversion = ")[^"]*(")/$1$ENV{VERSION}$2/
        or die "no version under [workspace.package]\n"
' "$manifest"
cargo update --workspace --manifest-path "$manifest"
