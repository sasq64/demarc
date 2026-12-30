#!/bin/sh
# Rebuild boombox.blend and boombox.glb. Takes about a minute.
set -e
cd "$(dirname "$0")"
WORK=${1:-$(mktemp -d)}
mkdir -p "$WORK" textures
blender -b -t 5 --python-exit-code 1 -P build_boombox.py -- geo "$WORK"
python3 -B make_textures.py "$WORK"
blender -b -t 5 --python-exit-code 1 -P build_boombox.py -- final "$WORK"
