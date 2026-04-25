#!/usr/bin/env bash
set -euo pipefail

usage() {
  printf 'usage: %s <tag> [commit-ish]\n' "$0" >&2
}

if [ "$#" -lt 1 ] || [ "$#" -gt 2 ]; then
  usage
  exit 2
fi

tag="$1"
commitish="${2:-HEAD}"

case "$tag" in
  v*.*.*) ;;
  *) exit 0 ;;
esac

tag_version="${tag#v}"

cargo_toml="$(git show "${commitish}:Cargo.toml" 2>/dev/null || true)"
cargo_version="$(printf '%s\n' "$cargo_toml" | awk '
  /^\[package\][[:space:]]*$/ { in_package = 1; next }
  /^\[/ { in_package = 0 }
  in_package && /^[[:space:]]*version[[:space:]]*=/ {
    line = $0
    sub(/^[^=]*=[[:space:]]*"/, "", line)
    sub(/".*$/, "", line)
    print line
    exit
  }
')"

if [ -z "$cargo_version" ]; then
  printf 'release tag %s: could not read [package] version from Cargo.toml at %s\n' "$tag" "$commitish" >&2
  exit 1
fi

if [ "$cargo_version" != "$tag_version" ]; then
  printf 'release tag %s does not match Cargo.toml version %s at %s\n' "$tag" "$cargo_version" "$commitish" >&2
  exit 1
fi
