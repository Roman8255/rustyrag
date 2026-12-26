#!/bin/sh
# Draws assets/icon.png again from assets/icon.svg.
. "$(dirname "$0")/common.sh"
need rsvg-convert "macOS: brew install librsvg"
rsvg-convert -w 1024 -h 1024 assets/icon.svg -o assets/icon.png
