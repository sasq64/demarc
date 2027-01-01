#!/bin/sh
# Rebuild trashcan.blend and trashcan.glb. Takes a few seconds.
set -e
cd "$(dirname "$0")"
WORK=${1:-$(mktemp -d)}
mkdir -p "$WORK" textures
blender -b -t 5 --python-exit-code 1 -P build_trashcan.py -- geo "$WORK"
uv run -q --no-project --with pillow --with numpy python -B make_textures.py "$WORK"
blender -b -t 5 --python-exit-code 1 -P build_trashcan.py -- final "$WORK"
