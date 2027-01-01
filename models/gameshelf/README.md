# Pine shelf unit for board games, for realtime VR

A low, wide open shelf unit in lacquered pine, the desk's wood, as stood in a
rec room around 1980: two sides, a top that is 10 mm over the sides and the
front, a plinth set back 30 mm, a bottom shelf, a middle shelf in two halves,
a divider and a hardboard back. No doors.

- `gameshelf.glb`: the model with PNG textures.
- `gameshelf.blend`: source scene.

| | |
|---|---|
| Triangles | 568 |
| Meshes / materials | 1 / 1 opaque (`GameShelf`) |
| Textures | 2048 base color, 2048 normal, 2048 occlusion-roughness-metallic (the atlas is 90% full at 1.06 to 1.18 mm a texel) |
| Units | metres: 1.60 wide, 0.40 deep, 0.85 high |

One node, `GameShelf`, never scaled: its origin is on the floor under the
middle of its footprint, x ±0.80, y ±0.20. It opens to -Y in Blender, its back
is at +Y.

## Where things go

| Surface | Top at z | x | y |
|---|---|---|---|
| Top, flat to 2 mm from its edges | 0.850 | -0.80 .. 0.80 | -0.20 .. 0.20 |
| Middle shelf, left and right | 0.475 | ±(0.01 .. 0.77) | -0.186 .. 0.192 |
| Bottom shelf | 0.105 | ±(0.01 .. 0.77), under the divider too | -0.186 .. 0.192 |

Four bays, each clear 0.760 wide, 0.350 high and 0.378 deep on its shelf (0.382
from the sides' front edge at y -0.190 to the back at y 0.192; the top's edge
is at -0.200): lower z 0.105 .. 0.455, upper z 0.475 .. 0.825. The divider is
x ±0.010, the sides' inner faces x ±0.770. `BAYS` in `layout.py` has them in
mm, and `verify.py` checks that they are empty. A box of 0.40 x 0.27 x 0.08
lies flat four high, a long one (0.51 x 0.26) too.

## Rebuilding

    uv run --no-project --with pillow --with numpy ./build.sh
    blender -b --python-exit-code 1 -P verify.py
    blender -b -t 5 -P render.py -- out.png quarter|front|top|low [grey] [nonormal]

Dimensions and the texture atlas are in `layout.py`, in the form that
`../desk/make_textures.py` paints: `make_textures.py` here runs the desk's
painter over this model's boards, so a change to the desk's wood changes this
too (for `../make.py`, that file belongs in this model's `READS`). A board
named as one of the desk's (`Top`, `Side_Left`, `Leg_Front`) would get that
board's marks of use; the top is `Case_Top` for that reason. The painter
scuffs the sides and the plinth below 90 mm, as knocks from feet.

No photo was used: it is a box of boards, sized for board-game boxes.
