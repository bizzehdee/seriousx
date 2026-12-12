#!/usr/bin/env bash
# Makes the Linux tar.gz archive of SeriousX from the release build:
# target/package/seriousx-<version>-linux-x86_64.tar.gz, holding one folder,
# seriousx-<version>, with seriousx, LICENSE, NOTICE, and the files for a
# user to install: the desktop file com.bizzeh.seriousx.desktop, the icon
# com.bizzeh.seriousx.svg, and the udev rule
# 70-seriousx-xbox-controllers.rules, for the trigger motors of Xbox
# controllers on Bluetooth.
#
# Usage: packaging/linux/tar.sh [version]
# The version defaults to the workspace's. FORCE=1 replaces an archive.
set -euo pipefail

source "$(dirname "${BASH_SOURCE[0]}")/common.sh"

version="${1:-$(workspace_version)}"
[ -n "$version" ] || { echo "no version found" >&2; exit 1; }
binary="$(release_binary)"

name="seriousx-$version"
output="$root/target/package"
archive="$output/$name-linux-x86_64.tar.gz"
if [ -e "$archive" ] && [ "${FORCE:-0}" != 1 ]; then
    echo "$archive exists; set FORCE=1 to replace it" >&2
    exit 1
fi

# Staged in a fresh folder on a Linux file system, so that nothing left from
# an earlier run is packed and the files keep their modes, which a Windows
# drive does not.
stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
mkdir -p "$stage/$name" "$output"
install -m 0755 "$binary" "$stage/$name/seriousx"
install -m 0644 "$root/LICENSE" "$root/NOTICE" "$stage/$name/"
install -m 0644 "$root/packaging/linux/com.bizzeh.seriousx.desktop" "$stage/$name/"
install -m 0644 "$root/docs/design/logo.svg" "$stage/$name/com.bizzeh.seriousx.svg"
install -m 0644 "$root/packaging/linux/70-seriousx-xbox-controllers.rules" "$stage/$name/"

# Root as owner, and no names from this machine.
tar --create --gzip --file "$archive" --directory "$stage" \
    --owner=0 --group=0 --numeric-owner --sort=name "$name"
printf '%s\n' "$archive"
