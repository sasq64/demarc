#!/bin/sh
# Rebuild atarist.blend and atarist.glb. Takes about four minutes.
set -e
cd "$(dirname "$0")"
WORK=${1:-$(mktemp -d)}
mkdir -p "$WORK" textures
blender -b -t 5 --python-exit-code 1 -P build_atarist.py -- geo "$WORK" $2
uv run -q --no-project --with pillow --with numpy python make_textures.py "$WORK"
blender -b -t 5 --python-exit-code 1 -P build_atarist.py -- final "$WORK"
