#!/bin/sh
# Rebuild sc1224.blend and sc1224.glb. Takes about four minutes.
set -e
cd "$(dirname "$0")"
WORK=${1:-$(mktemp -d)}
mkdir -p "$WORK" textures
blender -b -t 5 --python-exit-code 1 -P build_sc1224.py -- geo "$WORK"
uv run --no-project --with pillow --with numpy python make_textures.py "$WORK"
blender -b -t 5 --python-exit-code 1 -P build_sc1224.py -- final "$WORK"
