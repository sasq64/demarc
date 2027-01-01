#!/bin/sh
# Rebuild the textures, dice.blend and dice.glb. Takes half a minute.
# python3 needs pillow and numpy: uv run --no-project --with pillow --with numpy ./build.sh
set -e
cd "$(dirname "$0")"
python3 -B make_textures.py
# Blender takes uv's Python packages when it finds uv's python3 first.
PATH="/usr/bin:/bin:$PATH" blender -b -t 5 --python-exit-code 1 -P build_dice.py
