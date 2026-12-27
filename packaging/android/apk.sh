#!/usr/bin/env bash
# Builds the Android app's APK into target/android.
#
# Usage: packaging/android/apk.sh [debug|release] [ABI...]
#
# debug (the default) is signed with the SDK's debug key, to try the app on a
# phone of one's own. release is not signed. ABI is arm64-v8a, which phones
# have, or x86_64, which the emulator has; both when none is given.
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
    *) echo "the first argument is debug or release; got '$kind'" >&2; exit 1 ;;
esac
if [ "$#" -eq 0 ]; then
    set -- arm64-v8a x86_64
fi

: "${ANDROID_HOME:?must be the folder of the Android SDK}"
export ANDROID_NDK_HOME="$ANDROID_HOME/ndk/29.0.14206865"
tools=("$ANDROID_NDK_HOME"/toolchains/llvm/prebuilt/*/bin)

# No release has an APK yet, so the app does not look for newer releases.
export SERIOUSX_UPDATED_BY_REPOSITORY=1

libraries="$target/android/libraries"
rm -rf "$libraries"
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
    cargo build --release --locked --manifest-path "$root/Cargo.toml" \
        -p seriousx-android --target "$triple"
    mkdir -p "$libraries/$abi"
    cp "$target/$triple/release/libseriousx_android.so" "$libraries/$abi/"
done

version="$(cargo metadata --no-deps --format-version 1 --manifest-path "$root/Cargo.toml" |
    grep -o '"name":"seriousx-android","version":"[^"]*"' |
    sed 's/.*"version":"\([^"]*\)"/\1/')"
gradle --project-dir "$root/packaging/android" --no-daemon --console=plain --quiet \
    --project-cache-dir "$target/android/gradle" \
    -Pseriousx.libraries="$libraries" \
    -Pseriousx.output="$target/android/app" \
    -Pseriousx.version="$version" \
    "$task"
find "$target/android/app/outputs/apk/$kind" -name '*.apk'
