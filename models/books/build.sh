#!/bin/sh
# Rebuild books.blend and books.glb. Takes a few seconds.
set -e
cd "$(dirname "$0")"
python3 -B make_textures.py
blender -b -t 5 --python-exit-code 1 -P build_books.py
