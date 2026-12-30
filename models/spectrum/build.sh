#!/bin/sh
# Rebuild spectrum.blend and spectrum.glb. Takes about three minutes.
set -e
cd "$(dirname "$0")"
WORK=${1:-$(mktemp -d)}
mkdir -p "$WORK" textures
blender -b -t 5 --python-exit-code 1 -P build_spectrum.py -- geo "$WORK"
python3 make_textures.py "$WORK"
blender -b -t 5 --python-exit-code 1 -P build_spectrum.py -- final "$WORK"
