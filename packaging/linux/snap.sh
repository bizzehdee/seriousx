#!/usr/bin/env bash
# Makes the snap of SeriousX, target/package/seriousx_<version>_amd64.snap
# (#296). It compiles the program itself, as a snap is updated by the store
# and so does not offer to look for a new version.
#
# Usage: packaging/linux/snap.sh [version]
# The version defaults to the workspace's. Needs snapcraft and Ubuntu 26.04,
# the system of the snap's base, and sudo unless root runs it: snapcraft
# installs what it needs on the system itself. It refuses a system that is
# attached to Ubuntu Pro: run its step there in a clean container of Ubuntu
# 26.04.
set -euo pipefail

source "$(dirname "${BASH_SOURCE[0]}")/common.sh"
version="${1:-$(workspace_version)}"
[ -n "$version" ] || { echo "no version found" >&2; exit 1; }

here="$root/packaging/linux/snap"
work="$target/snap"
export SERIOUSX_UPDATED_BY_REPOSITORY=1
cargo build --manifest-path "$root/Cargo.toml" --release --locked -p seriousx-app --target-dir "$work/cargo"

rm -rf "$work/project"
files="$work/project/files"
app=com.bizzeh.seriousx
install -D -m 0755 "$work/cargo/release/seriousx" "$files/bin/seriousx"
install -D -m 0755 "$here/launch" "$files/bin/launch"
install -D -m 0644 "$here/asound.conf" "$files/etc/asound.conf"
install -D -m 0644 "$here/snapshots.yaml" "$files/meta/snapshots.yaml"
install -D -m 0644 "$root/NOTICE" "$files/share/seriousx/NOTICE"
install -D -m 0644 "$root/docs/design/logo.svg" "$files/meta/gui/icon.svg"
install -D -m 0644 "$root/packaging/linux/$app.desktop" "$files/share/applications/$app.desktop"
sed -i 's|^Icon=.*|Icon=${SNAP}/meta/gui/icon.svg|' "$files/share/applications/$app.desktop"
sed "s/@VERSION@/$version/" "$here/snapcraft.yaml" > "$work/project/snapcraft.yaml"

mkdir -p "$target/package"
output="$target/package/seriousx_${version}_amd64.snap"
rm -f "$output"
# snapcraft installs the base and the drivers' snap, and reads the list of
# Ubuntu's packages, only as root (#300). Nothing else here needs root.
as_root=()
[ "$(id -u)" -eq 0 ] || as_root=(sudo)
(cd "$work/project" && "${as_root[@]}" "$(command -v snapcraft)" pack --destructive-mode --output made.snap)
"${as_root[@]}" chown -R "$(id -u):$(id -g)" "$work/project"
mv "$work/project/made.snap" "$output"
printf '%s\n' "$output"
