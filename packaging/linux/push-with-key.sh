#!/usr/bin/env bash
# Signs and uploads the packages in target/ppa as push.sh does, with a key
# that is not in the keyring of the user (#295). The release workflow uses it.
#
# Usage: packaging/linux/push-with-key.sh
# PPA_SIGNING_KEY is the secret key as text, without a passphrase.
set -euo pipefail

: "${PPA_SIGNING_KEY:?must hold the signing key}"
umask 077
GNUPGHOME="$(mktemp -d)"
export GNUPGHOME
trap 'gpgconf --kill all; rm -rf "$GNUPGHOME"' EXIT

gpg --batch --quiet --import <<< "$PPA_SIGNING_KEY"
# What signs and uploads has no use for it as a variable.
unset PPA_SIGNING_KEY
PPA_KEY="$(gpg --batch --list-secret-keys --with-colons | awk -F: '$1 == "fpr" { print $10; exit }')"
: "${PPA_KEY:?there is no secret key in PPA_SIGNING_KEY}"
export PPA_KEY
"$(dirname "${BASH_SOURCE[0]}")/push.sh"
