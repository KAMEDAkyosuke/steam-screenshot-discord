#!/bin/bash
# Builds steam-screenshot-discord from its sources in a Rust container
# (podman) into a static program, and installs it into the given directory.
#
#   build.sh SRC_DIR DEST_DIR
#
# SRC_DIR holds Cargo.toml, Cargo.lock and src/. The container image (about
# 1 GB) is removed afterwards unless it was already there; downloaded crates
# are kept in ~/.cache/steam-screenshot-discord/cargo for the next build.
set -euo pipefail

readonly IMAGE="docker.io/library/rust:alpine"

src="$(cd "${1:?usage: build.sh SRC_DIR DEST_DIR}" && pwd)"
dest="${2:?usage: build.sh SRC_DIR DEST_DIR}"
cache="${XDG_CACHE_HOME:-$HOME/.cache}/steam-screenshot-discord"
work="$cache/build"

command -v podman >/dev/null || { echo "podman is not available" >&2; exit 1; }
had_image=0
podman image exists "$IMAGE" && had_image=1
cleanup() {
    rm -rf "$work"
    ((had_image)) || podman rmi -f "$IMAGE" >/dev/null 2>&1 || true
}
trap cleanup EXIT

rm -rf "$work"
mkdir -p "$work/src" "$work/target" "$cache/cargo"
cp -R "$src/Cargo.toml" "$src/Cargo.lock" "$src/src" "$work/src/"

log="$cache/build.log"
if ! podman run --rm \
    -v "$work/src:/src:ro" \
    -v "$work/target:/target" \
    -v "$cache/cargo:/usr/local/cargo/registry" \
    -e CARGO_TARGET_DIR=/target \
    -w /src \
    "$IMAGE" \
    sh -c 'cargo test --release --locked && cargo build --release --locked' >"$log" 2>&1; then
    tail -n 30 "$log" >&2
    echo "Full log: $log" >&2
    exit 1
fi
mkdir -p "$dest"
install -m755 "$work/target/release/steam-screenshot-discord" "$dest/"
