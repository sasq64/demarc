# Waste paper bin for realtime VR

A round, slightly tapered bin of sheet steel, enamelled deep red, open at the
top: a rolled rim, a small bead at the foot, and the sheet's seam at the back.
It stands under the desk (`TRASH` in `models/room/plan.py`).

- `trashcan.glb`: the model, PNG textures.
- `trashcan.blend`: source scene.

| | |
|---|---|
| Triangles | 672 |
| Meshes / materials | 1 / 1 opaque (`TrashCan`) |
| Textures | 512 base color, 512 normal, 512 occlusion-roughness-metallic |
| Units | metres, real size: 300 mm high, 270 mm across the rim, 213 mm across the foot's bead |
| Bounding box | x -0.135..0.135, y -0.135..0.135, z 0..0.300 |

The origin is on the floor under its middle. The seam is at +Y.

## Node

    TrashCan   the whole bin, one mesh

It is an open vessel: the outer wall, the rim (a bead of 4 mm, 135 mm at its
widest), the inner wall 2 mm inside the outer, and the bottom's inside 6 mm
over the floor, 99 mm in radius. The mouth is 129 mm in radius at z = 0.30.
There is no underside: the foot's edge stands on the floor.

Paint: sRGB (150, 30, 28) outside at roughness 0.45, the inside a fifth darker
at 0.6, nothing metallic or emissive. Chips to the steel along the rim and the
foot and pale scuffs low on the outside are painted; the chips and the seam are
in the normal map too. The occlusion is baked on a floor under an open sky and
then lifted (to the power 0.6), as the inside was near black; it is also in the
base colour.

## Rebuilding

    ./build.sh                      # trashcan.blend and trashcan.glb, seconds
    blender -b --python-exit-code 1 -P verify.py
    blender -b -t 5 -P render.py -- out.png seat|side|back|top [grey] [nonormal]

Dimensions are in `layout.py`: the profile that is turned, with a normal for each
of its points (set as custom normals, so the long walls shade flat beside the
beads) and its share of the atlas. Colors are in `make_textures.py`, which needs
PIL and numpy and is run with `uv` by `build.sh`. The atlas is one strip: the
turn along U from the seam, the profile along V from the foot outside (bottom
of the picture) over the rim to the middle of the bottom inside.

## References

None: built to the sizes given, without photos.
