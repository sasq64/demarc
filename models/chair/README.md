# Jetson swivel chair for realtime VR

Bruno Mathsson's "Jetson" (DUX, 1969 on): a leather-wrapped tube loop on a
chrome swivel foot, a canvas sling with buttoned cognac leather padding and a
neck roll. No armrests; the low sides are the sling wrapped over the frame.

- `chair.glb`: the model with PNG textures.
- `chair.blend`: the same scene, textures linked from `textures/`.

| | |
|---|---|
| Triangles | 4,476 (seat: 3,882, foot: 594) |
| Meshes / materials | 2 / 1 opaque, `Chair` |
| Textures | 1024 base color, 1024 normal, 1024 occlusion-roughness-metallic |
| Units | metres, real size: 0.68 x 0.92 x 0.985; published 68 x 85-90 x 100-101 cm |

Seat 0.49 high at the front roll (12 cm thick) and 0.40 at its lowest; top bar
0.985; the back leans 36° from vertical; foot ring 0.52 across. The padding
stands 9 cm over the tube at the sides (`ROWS` in `layout.py`).
`renders/outline_on_photo.jpg` has the model's edges over the side photo.

## Nodes

    Chair            origin on the floor under the swivel axis; the sitter looks to +Y (Blender)
    ├── Chair_Foot   ring, four rods, the column's lower half
    └── Chair_Seat   all that swivels, origin on the axis: turn it about Z (Blender), Y in the .glb

The chrome and the aluminium column have faces of their own, metallic in the
texture. The buttons are in the mesh (11 mm deep) and the folds in the normal map.

## Rebuilding

    ./build.sh [workdir]            # chair.blend and chair.glb, 25 seconds
    blender -b --python-exit-code 1 -P verify.py
    blender -b -t 5 -P render.py -- out.png side|q3|front|back|near|sit [eevee] [grey] [lamp]

`build_chair.py geo` makes the meshes from the profiles in `layout.py` and
bakes occlusion; `make_textures.py` paints leather, canvas and metal around
it (it needs pillow and numpy, so `build.sh` runs it with `uv`); `final`
exports. Sizes and the atlas are in `layout.py`, colours in `make_textures.py`.

## References

Sizes from a true side photo scaled to the published height, checked against
front and three-quarter photos. Found through an image search:
1stdibs (`a.1stdibscdn.com`: `jetson_side_l.jpg`, the cognac and tan Jetsons of
dealer f_42391), Auctionet (items 3433070, 2626181, 4680729), Reprobruket and
vntg.com. `renders/photo_comparison.jpg` has the side and three-quarter
renders beside two of them.
