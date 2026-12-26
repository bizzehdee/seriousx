#!/usr/bin/env bash
# Makes the source that the Linux package repositories build without a
# network: seriousx-<version>.tar.xz, holding the files of a commit at that
# version, and every crate of Cargo.lock in vendor/ (#219).
#
# Usage: packaging/linux/vendored-source.sh X.Y.Z <commit> <output folder>
# It needs the network, as cargo fetches the crates.
set -euo pipefail

version="${1:?the version X.Y.Z is missing}"
commit="${2:?the commit is missing}"
output="$(realpath -m "${3:?the output folder is missing}")"
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
name="seriousx-$version"

stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
git -C "$root" archive --prefix="$name/" "$commit" | tar --extract --directory "$stage"
bash "$stage/$name/packaging/set-version.sh" "$version"

# From inside the folder, so that the configuration names vendor/ alone.
cd "$stage/$name"
mkdir -p .cargo
cargo vendor --locked vendor > .cargo/config.toml

# The same input gives the same archive: Launchpad refuses a second source
# of a version that differs from the first.
mkdir -p "$output"
tar --create --directory "$stage" --sort=name --owner=0 --group=0 --numeric-owner \
    --mtime="@$(git -C "$root" log -1 --format=%ct "$commit")" "$name" |
    xz --threads=0 > "$output/$name.tar.xz"
printf '%s\n' "$output/$name.tar.xz"
