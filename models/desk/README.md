# Pine writing desk for realtime VR

A late 70s Scandinavian desk in lacquered solid pine: a top on a leg frame to
the left and a unit of three drawers to the right.

- `desk.glb`: the model with PNG textures.
- `desk.blend`: source scene.

| | |
|---|---|
| Triangles | 2,662 (body: 874, each drawer: 596) |
| Meshes / materials | 4 / 1 opaque |
| Textures | 2048 base color, 2048 normal, 2048 occlusion-roughness-metallic |
| Texel size | top 0.8 mm, drawer fronts 0.9 mm, other outer faces 1.3 mm |
| Units | metres: 1.40 wide, 0.75 deep, top surface at 0.72 |

## Nodes

    Desk                origin on the floor, under the middle of the top
    ├── Desk_Body
    ├── Drawer_1        the top one; origin in the middle of its front face
    ├── Drawer_2
    └── Drawer_3

To open a drawer, raise its local Z (glTF, Y up) by up to 0.45. In Blender that
is towards -Y. Each drawer is an open box, and its occlusion is baked as it looks
pulled out. The body's is baked with the drawers in.

The front is -Y in Blender. The knee room is 0.935 wide and 0.622 high: the apron at the front is at 0.632, the
rail at the back at 0.622.

## Rebuilding

    ./build.sh
    blender -b --python-exit-code 1 -P verify.py
    blender -b -t 5 -P render.py -- out.png front|seat|left|top|edge|drawers|back|under [open] [eevee]

Dimensions and the texture atlas are in `layout.py`: every face of every board
has its own rectangle. The wood in `make_textures.py` is a solid texture, so
grain, edges and end grain agree, and the marks of use are painted over it.

## References

Second-hand listings on finn.no (a Bohus pine desk, a 1970s pine drawer unit)
and chairish.com (a 1970s Swedish pine desk). `renders/photo_comparison.jpg`
shows two of them next to the model.
