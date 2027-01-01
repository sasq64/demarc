#!/bin/sh
# Rebuild shell.blend and shell.glb, about a minute. The painter needs pillow and numpy:
#   PY="uv run --no-project --with pillow --with numpy python" ./build_shell.sh
set -e
cd "$(dirname "$0")"
${PY:-python3} shell_textures.py
blender -b -t 5 --python-exit-code 1 -P build_shell.py
