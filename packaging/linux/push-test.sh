#!/usr/bin/env bash
# Tests push.sh with stand-ins for debsign and dput: nothing is signed or
# sent (#302).
#
# Usage: packaging/linux/push-test.sh
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir "$work/bin"

printf '#!/bin/sh\nexit 0\n' > "$work/bin/debsign"
# Refuses a package as often as the file refuse-<release> says. As the real
# one, it ends at the first refusal and leaves a file beside what it sent.
cat > "$work/bin/dput" <<'STUB'
#!/usr/bin/env bash
shift
for changes in "$@"; do
    release="$(basename "$changes" _source.changes)"
    echo "$release" >> "$WORK/attempts"
    left="$(cat "$WORK/refuse-$release" 2>/dev/null || echo 0)"
    if [ "$left" -gt 0 ]; then
        echo $((left - 1)) > "$WORK/refuse-$release"
        echo "550 Requested action not taken: internal server error"
        exit 1
    fi
    touch "${changes%.changes}.ppa.upload"
done
STUB
chmod +x "$work/bin/debsign" "$work/bin/dput"

failed=0
check() { # name, expected, found
    if [ "$2" = "$3" ]; then
        echo "ok: $1"
    else
        echo "FAILED: $1: expected '$2', found '$3'" >&2
        failed=1
    fi
}

# Starts again with three packages that were not sent.
prepare() {
    rm -rf "$work/target" "$work"/refuse-* "$work/attempts"
    mkdir -p "$work/target/ppa"
    touch "$work/target/ppa/"{a,b,c}_source.changes
}

push() {
    status=0
    WORK="$work" PATH="$work/bin:$PATH" CARGO_TARGET_DIR="$work/target" \
        PPA_RETRY_WAIT=0 "$here/push.sh" > "$work/output" 2>&1 || status=$?
}

attempts() { grep -cx "$1" "$work/attempts" || true; }
sent() { (cd "$work/target/ppa" && echo *.ppa.upload); }
all="a_source.ppa.upload b_source.ppa.upload c_source.ppa.upload"

prepare
push
check "all are sent" "0 $all" "$status $(sent)"

prepare
echo 1 > "$work/refuse-b"
push
check "one refused once is sent on the next attempt" "0 $all" "$status $(sent)"
check "what was sent is not sent again" "1 2 1" "$(attempts a) $(attempts b) $(attempts c)"

prepare
echo 99 > "$work/refuse-b"
push
check "one refused each time does not stop the others" \
    "a_source.ppa.upload c_source.ppa.upload" "$(sent)"
check "one refused each time is an error" "1" "$status"
check "the attempts end" "4" "$(attempts b)"
check "the error names it" "not uploaded: b_source.changes" "$(tail -n 1 "$work/output")"

prepare
touch "$work/target/ppa/a_source.ppa.upload"
push
check "one sent by an earlier run is left out" "0 0 1 1" \
    "$status $(attempts a) $(attempts b) $(attempts c)"

exit "$failed"
