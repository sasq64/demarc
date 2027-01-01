#!/bin/sh
# Rebuild rectables.blend and rectables.glb. Takes about two minutes.
# make_textures.py needs pillow and numpy: PY="uv run --no-project --with pillow --with numpy python" ./build.sh
set -e
cd "$(dirname "$0")"
WORK=${1:-$(mktemp -d)}
mkdir -p "$WORK" textures
blender -b -t 5 --python-exit-code 1 -P build_rectables.py -- geo "$WORK"
${PY:-python3} -B make_textures.py "$WORK"
blender -b -t 5 --python-exit-code 1 -P build_rectables.py -- final "$WORK"
