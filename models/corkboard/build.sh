#!/bin/sh
# Rebuild corkboard.blend and corkboard.glb. Takes a few seconds.
set -e
cd "$(dirname "$0")"
mkdir -p textures
uv run -q --no-project --with pillow --with numpy --with scipy python -B make_textures.py
blender -b -t 5 --python-exit-code 1 -P build_corkboard.py
