#!/bin/sh
# Rebuild 1084.blend and 1084.glb. Takes about a minute.
set -e
cd "$(dirname "$0")"
WORK=${1:-$(mktemp -d)}
mkdir -p "$WORK" textures
blender -b --python-exit-code 1 -P build_1084.py -- geo "$WORK"
python3 make_textures.py "$WORK"
blender -b --python-exit-code 1 -P build_1084.py -- final "$WORK"
