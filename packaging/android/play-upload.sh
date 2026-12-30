#!/usr/bin/env bash
# Sends a signed bundle to a track of the app's page on Google Play (#279).
# The app has to exist there, with a first bundle uploaded by hand.
#
# Usage: packaging/android/play-upload.sh SIGNED.aab [TRACK] [STATUS]
#
# TRACK is internal, for internal testing, when none is given. Google's guide
# calls that one "qa", which the service does not know. STATUS
# is draft (the default), which waits in Play Console, or completed, which
# goes to the testers at once. PLAY_ACCESS_TOKEN is a token for the scope
# https://www.googleapis.com/auth/androidpublisher. Needs curl and jq.
set -euo pipefail

bundle="${1:?the signed bundle is missing}"
track="${2:-internal}"
status="${3:-draft}"
: "${PLAY_ACCESS_TOKEN:?must hold the access token}"
case "$track" in
    internal | alpha | beta) ;;
    # The owner releases to everyone, in Play Console.
    *) echo "the track is internal, alpha or beta; got '$track'" >&2; exit 1 ;;
esac
case "$status" in
    draft | completed) ;;
    *) echo "the status is draft or completed; got '$status'" >&2; exit 1 ;;
esac

package=com.bizzeh.seriousx
# PLAY_API is another address only in the test of this script.
api="${PLAY_API:-https://androidpublisher.googleapis.com}"
edits="androidpublisher/v3/applications/$package/edits"

# Sends a request, and prints the answer. The token goes to curl through a
# file descriptor, so that no process list shows it.
call() {
    local answer code
    answer="$(curl --silent --show-error --max-time 600 --write-out '\n%{http_code}' \
        --config <(printf 'header = "Authorization: Bearer %s"\n' "$PLAY_ACCESS_TOKEN") "$@")"
    code="${answer##*$'\n'}"
    answer="${answer%$'\n'*}"
    if [ "$code" != 200 ]; then
        echo "Google Play answered $code: $(jq -r '.error.message? // empty' <<< "$answer" 2> /dev/null)" >&2
        return 1
    fi
    printf '%s' "$answer"
}

edit="$(call --request POST --header 'Content-Length: 0' "$api/$edits" | jq -er .id)"
version="$(call --request POST --header 'Content-Type: application/octet-stream' \
    --upload-file "$bundle" "$api/upload/$edits/$edit/bundles?uploadType=media" |
    jq -er .versionCode)"
release="$(jq -n --arg track "$track" --arg version "$version" --arg status "$status" \
    '{track: $track, releases: [{versionCodes: [$version], status: $status}]}')"
call --request PUT --header 'Content-Type: application/json' --data "$release" \
    "$api/$edits/$edit/tracks/$track" > /dev/null
# Nothing changes on Google Play before this.
call --request POST --header 'Content-Length: 0' "$api/$edits/$edit:commit" > /dev/null
echo "version code $version is on the track $track, as $status"
