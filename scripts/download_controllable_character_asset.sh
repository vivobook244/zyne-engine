#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
asset_dir="$repo_root/assets/showcase/controllable-character"
asset_path="$asset_dir/evonx-knight-rigged.glb"
asset_url="https://evonx.ai/evonx-knight-rigged.glb"

mkdir -p "$asset_dir"

if [[ -s "$asset_path" ]]; then
    magic="$(od -An -N4 -t x1 "$asset_path" | tr -d ' \n')"
    if [[ "$magic" == "676c5446" ]]; then
        printf 'Showcase character already present: %s\n' "$asset_path"
        exit 0
    fi
    rm -f "$asset_path"
fi

printf 'Downloading the CC0 EvonX Knight showcase character...\n'
curl --fail --location --retry 3 --output "$asset_path.tmp" "$asset_url"
magic="$(od -An -N4 -t x1 "$asset_path.tmp" | tr -d ' \n')"
if [[ "$magic" != "676c5446" ]]; then
    rm -f "$asset_path.tmp"
    printf 'Downloaded file is not a valid GLB (expected glTF magic 676c5446).\n' >&2
    exit 1
fi

mv "$asset_path.tmp" "$asset_path"
printf 'Character asset ready: %s\n' "$asset_path"
