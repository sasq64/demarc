#!/bin/sh
# Rebuild room.blend, room.glb and the lightmaps from the parts' .glb files.
set -e
cd "$(dirname "$0")"
blender -b -t "${THREADS:-12}" --python-exit-code 1 -P build_room.py -- "$@"
