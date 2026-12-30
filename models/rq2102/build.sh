#!/bin/sh
# Rebuild rq2102.blend and rq2102.glb. Takes about a minute.
set -e
cd "$(dirname "$0")"
WORK=${1:-$(mktemp -d)}
mkdir -p "$WORK" textures
blender -b -t 5 --python-exit-code 1 -P build_rq2102.py -- geo "$WORK"
uv run -q --no-project --with pillow --with numpy python -B make_textures.py "$WORK"
blender -b -t 5 --python-exit-code 1 -P build_rq2102.py -- final "$WORK"
