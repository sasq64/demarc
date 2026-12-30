#!/bin/sh
# Rebuild magholder.blend and magholder.glb. Takes a few seconds.
set -e
cd "$(dirname "$0")"
WORK=${1:-$(mktemp -d)}
mkdir -p "$WORK" textures
blender -b -t 5 --python-exit-code 1 -P build_magholder.py -- geo "$WORK"
uv run --no-project --with pillow --with numpy python -B make_textures.py
blender -b -t 5 --python-exit-code 1 -P build_magholder.py -- final "$WORK"
