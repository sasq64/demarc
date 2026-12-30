#!/bin/sh
# Rebuild window.blend and window.glb. Takes about ten minutes, most of it the street's light.
set -e
cd "$(dirname "$0")"
WORK=${1:-$(mktemp -d)}
mkdir -p "$WORK" textures
python3 make_textures.py pre "$WORK"
blender -b -t 5 --python-exit-code 1 -P build_window.py -- geo "$WORK" $2
python3 make_textures.py post "$WORK"
blender -b -t 5 --python-exit-code 1 -P build_window.py -- final "$WORK"
