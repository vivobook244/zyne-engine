#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
asset_dir="$repo_root/assets/showcase/controllable-character"
asset_path="$asset_dir/vuena-knight.glb"
asset_url="https://raw.githubusercontent.com/Vuena/free-low-poly-characters-cc0/main/GLB/blocky_03_knight.glb"

mkdir -p "$asset_dir"

if [[ -s "$asset_path" ]]; then
    magic="$(od -An -N4 -t x1 "$asset_path" | tr -d ' \n')"
    if [[ "$magic" == "676c5446" ]]; then
        printf 'Showcase character already present: %s\n' "$asset_path"
        exit 0
    fi
    rm -f "$asset_path"
fi

printf 'Downloading the CC0 Vuena Knight showcase character...\n'
curl --fail --location --retry 3 --output "$asset_path.tmp" "$asset_url"
magic="$(od -An -N4 -t x1 "$asset_path.tmp" | tr -d ' \n')"
if [[ "$magic" != "676c5446" ]]; then
    rm -f "$asset_path.tmp"
    printf 'Downloaded file is not a valid GLB (expected glTF magic 676c5446).\n' >&2
    exit 1
fi

mv "$asset_path.tmp" "$asset_path"
printf 'Character asset ready: %s\n' "$asset_path"
