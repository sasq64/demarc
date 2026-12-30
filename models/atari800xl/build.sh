#!/bin/sh
# Rebuild atari800xl.blend and atari800xl.glb. Takes about four minutes.
set -e
cd "$(dirname "$0")"
WORK=${1:-$(mktemp -d)}
mkdir -p "$WORK" textures
blender -b -t 5 --python-exit-code 1 -P build_atari800xl.py -- geo "$WORK"
python3 make_textures.py "$WORK"
blender -b -t 5 --python-exit-code 1 -P build_atari800xl.py -- final "$WORK"
