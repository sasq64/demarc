#!/bin/sh
# Rebuild gameshelf.blend and gameshelf.glb. Takes about two minutes.
set -e
cd "$(dirname "$0")"
WORK=${1:-$(mktemp -d)}
mkdir -p "$WORK" textures
blender -b -t 5 --python-exit-code 1 -P build_gameshelf.py -- geo "$WORK"
python3 -B make_textures.py "$WORK"
blender -b -t 5 --python-exit-code 1 -P build_gameshelf.py -- final "$WORK"
