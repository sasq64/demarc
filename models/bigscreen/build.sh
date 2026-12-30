#!/bin/sh
# Rebuild bigscreen.blend and bigscreen.glb. Takes seconds.
set -e
cd "$(dirname "$0")"
python3 make_textures.py
blender -b --python-exit-code 1 -P build_bigscreen.py
