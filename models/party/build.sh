#!/bin/sh
# Rebuild party.blend, party.glb and the lightmaps. `textures` paints the textures first.
set -e
cd "$(dirname "$0")"
if [ "$1" = textures ]; then
    shift
    python3 make_textures.py
fi
blender -b -t "${THREADS:-12}" --python-exit-code 1 -P build_party.py -- "$@"
