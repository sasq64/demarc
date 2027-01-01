# Cork notice board for realtime VR

A board of pressed cork in a mitred frame of light birch, 800 x 500 x 16 mm. It hangs on the window wall behind the
desk, under the shelf and between its brackets (`CORKBOARD` in `../room/plan.py`).

One node, `CorkBoard`, 1 opaque material, 2048 base colour, normal and ORM. The origin is on the wall, behind the
board's middle; X is along the wall and it faces -Y. The cork is 756 x 456 mm, 8 mm off the wall, 8 mm in from the
frame's front (`CORK` in the plan): demarc-vr puts its notes there. The cork and the frame have vertices every 50 mm
for the light.

    ./build.sh                      # seconds
    blender -b --python-exit-code 1 -P verify.py
    blender -b -t 5 -P render.py -- out.png front|corner

Sizes and the atlas are in `layout.py`, the colours in `make_textures.py`. It is drawn as the wall is
(`xr/render/hung.rs`), with no normal map or direction of light, so the frame's relief is painted in the base colour. Built without photos.
