#!/bin/sh
# Rebuild ps2_55sx.blend and ps2_55sx.glb. Needs pillow and numpy:
#   uv run -q --no-project --with pillow --with numpy ./build.sh [workdir]
set -e
cd "$(dirname "$0")"
WORK=${1:-$(mktemp -d)}
mkdir -p "$WORK" textures
blender -b -t 5 --python-exit-code 1 -P build_ps2_55sx.py -- geo "$WORK" $NOAO
python3 -B make_textures.py "$WORK"
blender -b -t 5 --python-exit-code 1 -P build_ps2_55sx.py -- final "$WORK"
