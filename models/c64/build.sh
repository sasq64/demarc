#!/bin/sh
# Rebuild c64.blend and c64.glb. Takes about a minute and a half.
set -e
cd "$(dirname "$0")"
WORK=${1:-$(mktemp -d)}
mkdir -p "$WORK" textures
blender -b --python-exit-code 1 -P build_c64.py -- geo "$WORK"
python3 make_textures.py "$WORK"
blender -b --python-exit-code 1 -P build_c64.py -- final "$WORK"
