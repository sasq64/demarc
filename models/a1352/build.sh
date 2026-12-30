#!/bin/sh
# Rebuild a1352.blend and a1352.glb. Takes about a minute.
set -e
cd "$(dirname "$0")"
WORK=${1:-$(mktemp -d)}
mkdir -p "$WORK" textures
blender -b --python-exit-code 1 -P build_a1352.py -- geo "$WORK"
python3 make_textures.py "$WORK"
blender -b --python-exit-code 1 -P build_a1352.py -- final "$WORK"
