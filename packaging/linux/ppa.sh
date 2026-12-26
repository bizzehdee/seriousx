#!/usr/bin/env bash
# Makes the source packages that Launchpad builds for the PPA, one for each
# Ubuntu release, in target/ppa (#219). They are not signed: the owner signs
# and uploads them (docs/working-rules.md).
#
# Usage: packaging/linux/ppa.sh X.Y.Z [commit]
# The commit defaults to the tag release/X.Y.Z. PPA_REVISION=2 makes a second
# package of a version, as Launchpad takes each package version once.
set -euo pipefail

version="${1:?the version X.Y.Z is missing}"
commit="${2:-release/$version}"
revision="${PPA_REVISION:-1}"
# Each release's name and number.
releases=("noble 24.04" "resolute 26.04" "stonking 26.10")

source "$(dirname "${BASH_SOURCE[0]}")/common.sh"
output="$target/ppa"
rm -rf "$output"
mkdir -p "$output"

archive="$(bash "$root/packaging/linux/vendored-source.sh" "$version" "$commit" "$output" | tail -n 1)"
mv "$archive" "$output/seriousx_$version.orig.tar.xz"
tar --extract --file "$output/seriousx_$version.orig.tar.xz" --directory "$output"
source_folder="$output/seriousx-$version"
cp -r "$source_folder/packaging/linux/debian" "$source_folder/debian"

maintainer="$(sed -n 's/^Maintainer: //p' "$source_folder/debian/control")"
date="$(git -C "$root" log -1 --format=%cD "$commit")"
for release in "${releases[@]}"; do
    read -r series number <<< "$release"
    cat > "$source_folder/debian/changelog" <<CHANGELOG
seriousx ($version-0ppa$revision~ubuntu$number.1) $series; urgency=medium

  * SeriousX $version: https://github.com/bizzehdee/seriousx/releases/tag/release/$version

 -- $maintainer  $date
CHANGELOG
    # -d: the build dependencies are Launchpad's to have, not this computer's.
    (cd "$source_folder" && dpkg-buildpackage --build=source --no-sign -d -sa)
done
ls "$output"/*_source.changes
