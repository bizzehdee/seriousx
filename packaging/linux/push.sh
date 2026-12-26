#!/usr/bin/env bash
# Signs the source packages that ppa.sh made last, in target/ppa, and uploads
# them to the PPA, where Launchpad builds and publishes them (#219). It asks
# for the passphrase of the owner's key, which debsign finds by the name and
# email in the packages. What has been uploaded before is left out.
#
# Usage: packaging/linux/push.sh
# PPA=ppa:name/other uploads to another PPA.
set -euo pipefail

source "$(dirname "${BASH_SOURCE[0]}")/common.sh"
ppa="${PPA:-ppa:bizzehdee/seriousx}"

shopt -s nullglob
waiting=()
for changes in "$target"/ppa/*_source.changes; do
    # dput leaves this file beside a package that it has uploaded.
    if [ -e "${changes%.changes}.ppa.upload" ]; then
        echo "uploaded before: $(basename "$changes")"
    else
        waiting+=("$changes")
    fi
done
if [ "${#waiting[@]}" -eq 0 ]; then
    echo "nothing to upload in $target/ppa; make the packages with packaging/linux/ppa.sh X.Y.Z" >&2
    exit 1
fi

debsign --no-re-sign "${waiting[@]}"
dput "$ppa" "${waiting[@]}"
