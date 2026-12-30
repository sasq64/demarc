#!/bin/sh
# Rebuild a1200.blend and a1200.glb. Takes about two minutes.
set -e
cd "$(dirname "$0")"
WORK=${1:-$(mktemp -d)}
mkdir -p "$WORK" textures
blender -b --python-exit-code 1 -P build_a1200.py -- geo "$WORK"
python3 make_textures.py "$WORK"
blender -b --python-exit-code 1 -P build_a1200.py -- final "$WORK"
