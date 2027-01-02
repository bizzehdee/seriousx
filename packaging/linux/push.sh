#!/usr/bin/env bash
# Signs the source packages that ppa.sh made last, in target/ppa, and uploads
# them to the PPA, where Launchpad builds and publishes them (#219). It asks
# for the passphrase of the owner's key, which debsign finds by the name and
# email in the packages. What has been uploaded before is left out.
#
# Usage: packaging/linux/push.sh
# PPA=ppa:name/other uploads to another PPA. PPA_KEY=fingerprint signs with
# that key instead, as the release workflow does (#295). PPA_RETRY_WAIT=60 is
# the wait in seconds before what was refused is tried again.
set -euo pipefail

source "$(dirname "${BASH_SOURCE[0]}")/common.sh"
ppa="${PPA:-ppa:bizzehdee/seriousx}"
retry_wait="${PPA_RETRY_WAIT:-60}"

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

key=()
if [ -n "${PPA_KEY:-}" ]; then
    key=("-k$PPA_KEY")
fi
debsign --no-re-sign "${key[@]}" "${waiting[@]}"

# Launchpad's server refuses a file at times with an internal error, and takes
# it later (#302). Each package has a dput of its own, as dput ends at the
# first error.
attempts=4
for ((attempt = 1; ; attempt++)); do
    refused=()
    for changes in "${waiting[@]}"; do
        dput "$ppa" "$changes" || refused+=("$changes")
    done
    if [ "${#refused[@]}" -eq 0 ]; then
        exit 0
    fi
    if [ "$attempt" -eq "$attempts" ]; then
        break
    fi
    echo "attempt $attempt of $attempts: ${#refused[@]} not uploaded; trying again in $retry_wait s" >&2
    sleep "$retry_wait"
    waiting=("${refused[@]}")
done
for changes in "${refused[@]}"; do
    echo "not uploaded: $(basename "$changes")" >&2
done
exit 1
