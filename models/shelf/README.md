# Pine wall shelf for realtime VR

A shelf in lacquered pine, the desk's wood, as hung over a desk around 1990:
one board on two wooden brackets of the plain kind, each a leg on the wall,
an arm under the board and a brace between them.

- `shelf.glb`: the model with PNG textures.
- `shelf.blend`: source scene.

| | |
|---|---|
| Triangles | 282 |
| Meshes / materials | 1 / 1 opaque (`Shelf`) |
| Textures | 1024 base color, 1024 normal, 1024 occlusion-roughness-metallic |
| Units | metres: 1.20 wide, 0.38 deep, 0.258 high; the board is 22 mm thick |

One node, `Shelf`: its origin is on the wall, in the middle of the board's top
back edge. In Blender X is along the wall, the shelf reaches to -Y (0 to
-0.38) and down (0 to -0.258); the top is z = 0, flat and empty, for the disk
boxes. It sits flush on the wall: nothing is behind y = 0, and the faces
against the wall are left out. The brackets are 30 mm wide, their middles at
x = -0.45 and 0.45; the legs are 28 mm deep and end 0.258 under the top, the
arms reach to y = -0.30, and the braces are 24 mm square.

## Rebuilding

    uv run --no-project --with pillow --with numpy ./build.sh
    blender -b --python-exit-code 1 -P verify.py
    blender -b -t 5 -P render.py -- out.png seat|side|under|top [s=0.6] [grey]

`seat` is the view from `SEAT` in `../room/plan.py`, with the shelf where the
plan hangs it. `verify.py` checks the board against `SHELF_TOP` and the model
against `SHELF` there.

Dimensions and the texture atlas are in `layout.py`, in the form that
`../desk/make_textures.py` paints: `make_textures.py` here runs the desk's
painter over this model's boards, so a change to the desk's wood changes this
too. A board named as one of the desk's (`Top`, `Side_Left`, `Leg_Front`)
would get that board's marks of use. Heights in `layout.py` are from 1 m under
the top (`TOP`), as the painter scuffs what is less than 90 mm over its floor.
A brace is laid out and painted as a straight board and then mitred and
turned by `build_shelf.py` (`BRACES`).

No photo was used: it is a board on brackets, sized as the pine shelves of the time.
