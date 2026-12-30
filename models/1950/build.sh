#!/bin/sh
# Rebuild 1950.blend and 1950.glb. Takes about a minute.
set -e
cd "$(dirname "$0")"
WORK=${1:-$(mktemp -d)}
mkdir -p "$WORK" textures
blender -b -t 5 --python-exit-code 1 -P build_1950.py -- geo "$WORK"
uv run --no-project --with pillow --with numpy python -B make_textures.py "$WORK"
blender -b -t 5 --python-exit-code 1 -P build_1950.py -- final "$WORK"
