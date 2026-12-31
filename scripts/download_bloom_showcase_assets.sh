#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
asset_dir="$repo_root/assets/showcase/bloom"
mkdir -p "$asset_dir"

download_glb() {
    local name="$1"
    local url="$2"
    local destination="$asset_dir/$name"
    local temporary="$destination.tmp"

    if [[ -s "$destination" ]]; then
        local magic
        magic="$(od -An -N4 -t x1 "$destination" | tr -d ' \n')"
        if [[ "$magic" == "676c5446" ]]; then
            printf 'Asset already present: %s\n' "$destination"
            return
        fi
        rm -f "$destination"
    fi

    printf 'Downloading %s...\n' "$name"
    curl --fail --location --retry 3 --output "$temporary" "$url"
    local magic
    magic="$(od -An -N4 -t x1 "$temporary" | tr -d ' \n')"
    if [[ "$magic" != "676c5446" ]]; then
        rm -f "$temporary"
        printf 'Downloaded file is not a valid GLB: %s\n' "$name" >&2
        exit 1
    fi
    mv "$temporary" "$destination"
    printf 'Ready: %s\n' "$destination"
}

# Both models are released under CC0 1.0 Universal.
download_glb "crystal-cluster.glb" "https://spritefy.com/free-assets/models/crystal-cluster.glb"
download_glb "campfire.glb" "https://spritefy.com/free-assets/models/campfire.glb"
