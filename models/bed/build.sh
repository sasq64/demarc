#!/bin/sh
# Rebuild bed.blend and bed.glb. Takes about five minutes.
set -e
cd "$(dirname "$0")"
WORK=${1:-$(mktemp -d)}
mkdir -p "$WORK" textures
B="blender -b -t 5 --python-exit-code 1 -P build_bed.py --"
[ -n "$SKIP_SIM" ] || $B sim "$WORK"
$B geo "$WORK"
python3 make_textures.py "$WORK"
$B final "$WORK"
