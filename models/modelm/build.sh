#!/bin/sh
# Rebuild modelm.blend and modelm.glb. Takes about two minutes.
set -e
cd "$(dirname "$0")"
WORK=${1:-$(mktemp -d)}
mkdir -p "$WORK" textures
blender -b -t 5 --python-exit-code 1 -P build_modelm.py -- geo "$WORK" $2
uv run -q --no-project --with pillow --with numpy python make_textures.py "$WORK"
blender -b -t 5 --python-exit-code 1 -P build_modelm.py -- final "$WORK"
