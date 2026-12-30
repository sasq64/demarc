#!/bin/sh
# Rebuild 1702.blend and 1702.glb. Takes about a minute.
set -e
cd "$(dirname "$0")"
WORK=${1:-$(mktemp -d)}
mkdir -p "$WORK" textures
blender -b -t 5 --python-exit-code 1 -P build_1702.py -- geo "$WORK"
uv run -q --no-project --with pillow --with numpy python make_textures.py "$WORK"
blender -b -t 5 --python-exit-code 1 -P build_1702.py -- final "$WORK"
