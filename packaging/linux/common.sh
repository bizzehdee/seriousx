# Shared by the Linux packaging scripts: the repository, the workspace's
# version and the release build. Sourced, not run.

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
target="${CARGO_TARGET_DIR:-$root/target}"

# The version of the workspace, as cargo reads it.
workspace_version() {
    cargo metadata --no-deps --format-version 1 --manifest-path "$root/Cargo.toml" |
        grep -o '"name":"seriousx-app","version":"[^"]*"' |
        sed 's/.*"version":"\([^"]*\)"/\1/'
}

# The binary of the release build, which must exist.
release_binary() {
    local binary="$target/release/seriousx"
    if [ ! -x "$binary" ]; then
        echo "$binary is missing; run: cargo build --release --locked -p seriousx-app" >&2
        return 1
    fi
    printf '%s\n' "$binary"
}
