#!/usr/bin/env bash
# Builds the Android app's APK, or its bundle for Google Play, into
# target/android.
#
# Usage: packaging/android/apk.sh [debug|release|bundle|check] [ABI...]
#
# debug (the default) is signed with the SDK's debug key, to try the app on a
# phone of one's own. release is not signed, and nor is bundle, which
# sign-bundle.sh signs. ABI is arm64-v8a, which phones have, or x86_64, which
# the emulator has. When none is given, a bundle has the first and an APK both.
# check makes a bundle without the library, to find in a minute what stops
# Gradle, such as a file whose checksum is not known (#282).
#
# Needs ANDROID_HOME with platforms;android-36, build-tools;36.1.0 and
# ndk;29.0.14206865, the Rust targets of the ABIs, a JDK of 17 or later, and
# Gradle 9.9 as `gradle` on the PATH.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
target="${CARGO_TARGET_DIR:-$root/target}"
kind="${1:-debug}"
shift || true
case "$kind" in
    debug) task=assembleDebug ;;
    release) task=assembleRelease ;;
    bundle | check) task=bundleRelease ;;
    *) echo "the first argument is debug, release, bundle or check; got '$kind'" >&2; exit 1 ;;
esac
if [ "$kind" = check ]; then
    set --
elif [ "$#" -eq 0 ]; then
    set -- arm64-v8a
    [ "$kind" = bundle ] || set -- "$@" x86_64
fi
if [ "$kind" = bundle ]; then
    # Gradle takes the symbols out of the library, and puts them in the bundle
    # for Google Play's crash reports.
    export CARGO_PROFILE_RELEASE_STRIP=none
fi

: "${ANDROID_HOME:?must be the folder of the Android SDK}"
export ANDROID_NDK_HOME="$ANDROID_HOME/ndk/29.0.14206865"
tools=("$ANDROID_NDK_HOME"/toolchains/llvm/prebuilt/*/bin)

# No release has an APK yet, so the app does not look for newer releases.
export SERIOUSX_UPDATED_BY_REPOSITORY=1

libraries="$target/android/libraries"
output="$target/android/app"
if [ "$kind" = check ]; then
    libraries="$target/android/check/libraries"
    output="$target/android/check/app"
fi
rm -rf "$libraries"
mkdir -p "$libraries"
for abi in "$@"; do
    case "$abi" in
        arm64-v8a) triple=aarch64-linux-android ;;
        x86_64) triple=x86_64-linux-android ;;
        *) echo "the ABI is arm64-v8a or x86_64; got '$abi'" >&2; exit 1 ;;
    esac
    # The number is the oldest Android that the app runs on.
    clang="${tools[0]}/${triple}31-clang"
    name="${triple//-/_}"
    export "CC_$name=$clang" "CXX_$name=$clang++" "AR_$name=${tools[0]}/llvm-ar"
    export "CARGO_TARGET_${name^^}_LINKER=$clang"
    # The library names the source files of its errors. The home folder's
    # name, which can be the user's, is left out of them.
    export "CARGO_TARGET_${name^^}_RUSTFLAGS=--remap-path-prefix=$HOME=/build"
    cargo build --release --locked --manifest-path "$root/Cargo.toml" \
        -p seriousx-android --target "$triple"
    mkdir -p "$libraries/$abi"
    cp "$target/$triple/release/libseriousx_android.so" "$libraries/$abi/"
done

version="$(cargo metadata --no-deps --format-version 1 --manifest-path "$root/Cargo.toml" |
    grep -o '"name":"seriousx-android","version":"[^"]*"' |
    sed 's/.*"version":"\([^"]*\)"/\1/')"
code=()
if [ "$kind" = bundle ]; then
    # The seconds since 2020-01-01, which reach Google's limit in 2086.
    code=(-Pseriousx.versionCode="$(($(date -u +%s) - 1577836800))")
fi
gradle --project-dir "$root/packaging/android" --no-daemon --console=plain --quiet \
    --project-cache-dir "$target/android/gradle" \
    -Pseriousx.libraries="$libraries" \
    -Pseriousx.output="$output" \
    -Pseriousx.version="$version" "${code[@]}" \
    "$task"
if [ "$kind" = check ]; then
    echo "Gradle can make the bundle."
elif [ "$kind" = bundle ]; then
    find "$target/android/app/outputs/bundle/release" -name '*.aab'
else
    find "$target/android/app/outputs/apk/$kind" -name '*.apk'
fi
