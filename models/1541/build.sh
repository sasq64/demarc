#!/bin/sh
# Rebuild 1541.blend and 1541.glb. Takes about a minute.
set -e
cd "$(dirname "$0")"
WORK=${1:-$(mktemp -d)}
mkdir -p "$WORK" textures
blender -b -t 5 --python-exit-code 1 -P build_1541.py -- geo "$WORK"
python3 -B make_textures.py "$WORK"
blender -b -t 5 --python-exit-code 1 -P build_1541.py -- final "$WORK"
