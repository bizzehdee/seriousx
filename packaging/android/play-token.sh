#!/usr/bin/env bash
# Prints an access token for Google Play, made with the key of a service
# account (#279). It works for an hour at most, and only for Google Play.
#
# Usage: packaging/android/play-token.sh
#
# PLAY_SERVICE_ACCOUNT_JSON is the key, as Google gives it. Needs curl, jq and
# openssl.
set -euo pipefail

: "${PLAY_SERVICE_ACCOUNT_JSON:?must hold the key of the service account}"
# The key's own address for tokens is not used: the proof goes to Google only.
audience=https://oauth2.googleapis.com/token
# PLAY_TOKEN_API is another address only in the test of this script.
api="${PLAY_TOKEN_API:-$audience}"

field() {
    # No message of jq is shown, as it can hold a part of what it read.
    jq -er ".$1 | strings" <<< "$PLAY_SERVICE_ACCOUNT_JSON" 2> /dev/null || {
        echo "the key of the service account has no $1" >&2
        return 1
    }
}
base64url() {
    base64 --wrap=0 | tr '+/' '-_' | tr -d '='
}

email="$(field client_email)"
private_key="$(field private_key)"
now="$(date +%s)"
header="$(printf '{"alg":"RS256","typ":"JWT"}' | base64url)"
claims="$(jq -cn --arg iss "$email" --arg aud "$audience" --argjson now "$now" \
    '{iss: $iss, aud: $aud, iat: $now, exp: ($now + 900),
      scope: "https://www.googleapis.com/auth/androidpublisher"}' | base64url)"
# The key and the proof go through file descriptors, so that no process list
# shows them and no file keeps them.
signature="$(printf '%s' "$header.$claims" |
    openssl dgst -sha256 -sign <(printf '%s\n' "$private_key") -binary | base64url)"
answer="$(printf '%s' "$header.$claims.$signature" |
    curl --silent --show-error --max-time 60 --write-out '\n%{http_code}' \
        --data-urlencode 'grant_type=urn:ietf:params:oauth:grant-type:jwt-bearer' \
        --data-urlencode 'assertion@-' "$api")"
code="${answer##*$'\n'}"
answer="${answer%$'\n'*}"
if [ "$code" != 200 ]; then
    echo "Google answered $code: $(jq -r '.error_description? // .error? // empty' <<< "$answer" 2> /dev/null)" >&2
    exit 1
fi
jq -er '.access_token | strings' <<< "$answer" 2> /dev/null || {
    echo "Google's answer has no access token" >&2
    exit 1
}
