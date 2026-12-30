#!/bin/sh
# Rebuild nightstand.blend and nightstand.glb. Takes about a minute.
set -e
cd "$(dirname "$0")"
WORK=${1:-$(mktemp -d)}
mkdir -p "$WORK" textures
blender -b -t 5 --python-exit-code 1 -P build_nightstand.py -- geo "$WORK"
uv run --no-project --with pillow --with numpy python -B make_textures.py "$WORK"
blender -b -t 5 --python-exit-code 1 -P build_nightstand.py -- final "$WORK"
