#!/bin/sh
# Rebuild the textures, and each model's .blend and .glb. Takes a few seconds.
set -e
cd "$(dirname "$0")"
python3 -B make_textures.py "$@"
blender -b -t 5 --python-exit-code 1 -P build_media.py -- "$@"
