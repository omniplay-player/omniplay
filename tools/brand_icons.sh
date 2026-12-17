#!/bin/sh
# Make the 6 PNG window and desktop icons from the Orbit blue artwork (REQ-CLI-064).
# 16 and 32 px come from icon-small.svg, 48 px and larger from icon.svg.
# Only rsvg-convert. Same input gives the same files (same sha256).
# Run again after a change to the artwork, then commit the PNG files.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
src="$root/docs/brand/orbit/blue"
out="$root/assets/icons"
mkdir -p "$out"
for n in 16 32 48 64 128 256; do
    if [ "$n" -le 32 ]; then svg="$src/icon-small.svg"; else svg="$src/icon.svg"; fi
    rsvg-convert --format=png --width="$n" --height="$n" --output="$out/omniplay-$n.png" "$svg"
done
