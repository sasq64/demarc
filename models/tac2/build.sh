#!/bin/sh
# Rebuild tac2.blend and tac2.glb. Takes about a minute.
set -e
cd "$(dirname "$0")"
WORK=${1:-$(mktemp -d)}
mkdir -p "$WORK" textures
blender -b --python-exit-code 1 -P build_tac2.py -- geo "$WORK"
python3 -B make_textures.py "$WORK"
blender -b --python-exit-code 1 -P build_tac2.py -- final "$WORK"
