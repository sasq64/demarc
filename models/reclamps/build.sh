#!/bin/sh
# Rebuild reclamps.blend and reclamps.glb. Takes about two minutes.
set -e
cd "$(dirname "$0")"
WORK=${1:-$(mktemp -d)}
mkdir -p "$WORK" textures
blender -b -t 5 --python-exit-code 1 -P build_reclamps.py -- geo "$WORK"
uv run -q --no-project --with pillow --with numpy python -B make_textures.py "$WORK"
blender -b -t 5 --python-exit-code 1 -P build_reclamps.py -- final "$WORK"
