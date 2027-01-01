#!/bin/sh
# Rebuild painting.blend and painting.glb. Takes about a minute, most of it the brush strokes.
set -e
cd "$(dirname "$0")"
mkdir -p textures
uv run -q --no-project --with pillow --with numpy --with scipy python -B make_textures.py
blender -b -t 5 --python-exit-code 1 -P build_painting.py
