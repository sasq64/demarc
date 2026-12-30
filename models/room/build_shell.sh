#!/bin/sh
# Rebuild shell.blend and shell.glb. Takes about a minute.
# After changing the images in posters/ only:  ./build_shell.sh posters
set -e
cd "$(dirname "$0")"
WORK=$(mktemp -d)
mkdir -p textures
python3 posters.py
if [ "$1" = posters ] && [ -f shell.blend ]; then
    blender -b -t 5 --python-exit-code 1 -P build_shell.py -- export "$WORK"
    exit
fi
blender -b -t 5 --python-exit-code 1 -P build_shell.py -- geo "$WORK"
python3 shell_textures.py "$WORK"
blender -b -t 5 --python-exit-code 1 -P build_shell.py -- final "$WORK"
