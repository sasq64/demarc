# Pine bookcase for realtime VR

A plain bookcase in lacquered pine, the desk's wood: two sides, a head, five
shelves, a plinth and a hardboard back.

- `bookcase.glb`: the model with PNG textures.
- `bookcase.blend`: source scene.

| | |
|---|---|
| Triangles | 482 |
| Meshes / materials | 1 / 1 opaque |
| Textures | 2048 base color, 2048 normal, 2048 occlusion-roughness-metallic |
| Units | metres: 0.70 wide, 0.28 deep, 1.79 high |

One node, `Bookcase`: its origin is on the floor, in the plane of its back,
under the middle. It opens to +X in Blender, and stands with its back 14 mm
from the wall, clear of the skirting board. The tops of the shelves are at
0.098, 0.436, 0.774, 1.112 and 1.45, each with 320 mm over it for a magazine holder (310); the books of `../books` stand on the fourth.

## Rebuilding

    ./build.sh
    blender -b --python-exit-code 1 -P verify.py
    blender -b -t 5 -P render.py -- out.png front|seat|side|shelf

Dimensions and the texture atlas are in `layout.py`, in the form that
`../desk/make_textures.py` paints: `make_textures.py` here runs the desk's
painter over this model's boards, so a change to the desk's wood changes this
too. A board named as one of the desk's (`Top`, `Side_Left`, `Leg_Front`)
would get that board's marks of use.

No photo was used: it is a box of boards, sized as the pine bookcases of the time.
