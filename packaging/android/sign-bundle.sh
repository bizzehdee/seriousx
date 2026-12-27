#!/usr/bin/env bash
# Signs a bundle for Google Play with the upload key (#279).
#
# Usage: packaging/android/sign-bundle.sh UNSIGNED.aab KEYSTORE SIGNED.aab
#
# The key's alias in the keystore is "upload". The password is asked for, or
# read from UPLOAD_KEY_PASSWORD when that is set. Needs a JDK.
set -euo pipefail

if [ "$#" -ne 3 ]; then
    echo "usage: $0 UNSIGNED.aab KEYSTORE SIGNED.aab" >&2
    exit 1
fi
unsigned="$1"
keystore="$2"
signed="$3"

password=()
if [ -n "${UPLOAD_KEY_PASSWORD:-}" ]; then
    # By the variable's name, so that no process list shows the password.
    password=(-storepass:env UPLOAD_KEY_PASSWORD)
fi
# Its errors are on the standard output, among much else.
if ! said="$(jarsigner -keystore "$keystore" "${password[@]}" \
    -sigalg SHA256withRSA -digestalg SHA-256 \
    -signedjar "$signed" "$unsigned" upload)"; then
    echo "$said" >&2
    exit 1
fi

# jarsigner ends well for an unsigned file too, and says so only in words.
if ! LC_ALL=C jarsigner -J-Duser.language=en -verify "$signed" | grep -q '^jar verified'; then
    rm -f "$signed"
    echo "the signature of the bundle could not be verified" >&2
    exit 1
fi
echo "$signed"
