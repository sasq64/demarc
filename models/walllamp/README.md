# Wall reading lamp for realtime VR

A Swedish bed lamp (sänglampa) of the 1970s: a round wall plate, a swing arm
(a barrel on the plate, a bent tube and a stay under it) out to a knuckle
joint, and a cone shade in orange enamel, white inside, with a
ring of vent holes. A white cord hangs down the wall to a cord switch, where
the model ends.

- `walllamp.glb`: the model, PNG textures.
- `walllamp.blend`: source scene.

| | |
|---|---|
| Triangles | 1,293 (bulb 300) |
| Meshes / materials | 2 / 1 opaque (`WallLamp`), the bulb too |
| Textures | 512 base color, 512 normal, 512 occlusion-roughness-metallic |
| Units | metres, real size: 84 mm plate, 170 mm shade rim |
| Bounding box | x -0.085..0.085, y 0..0.496, z -0.249..0.042 |

The origin is the middle of the wall plate's back; the wall is at -Y and the
lamp reaches to +Y (Blender axes), inside the box of `WALL_LAMP` in
`models/room/plan.py`.

## Nodes

    WallLamp               plate, arm, knuckle, shade, socket, cord and switch
    └── WallLamp_Glow      the frosted bulb alone, origin at its centre

Nothing is posed: the arm stands straight out from the wall, and the barrel
and the knuckle are part of `WallLamp`. The vent holes are
painted, not cut. The bulb is near-white in the texture, with no occlusion
baked on it and none from it on the shade.

## The light

In the lamp's frame, Blender axes:

| | |
|---|---|
| Bulb centre | (0, 0.400, -0.0685) |
| Shade axis | (0, 0.2588, -0.9659), 15° off straight down, away from the wall |
| Opening half-angle, from the bulb's centre | 57.1° |
| Centre of the opening | (0, 0.4142, -0.1216) |

`python3 layout.py` prints the first three.

## Rebuilding

    ./build.sh                      # walllamp.blend and walllamp.glb; needs uv for numpy and pillow
    blender -b --python-exit-code 1 -P verify.py
    blender -b -t 5 -P render.py -- out.png front|side|three|seat|under|close|far [lit]

Dimensions are in `layout.py`, colors in `make_textures.py`.

## References

Proportions from shop and auction photos found by image search, not in the
repo: a white cone bed lamp on a flexible arm (img.tradera.net, item image
617871588), a pair of lamps on round wall plates with a knuckle joint
(img.tradera.net, 583623020), a pair of orange 1970s bed lamps with cord
switches (retrodeco.se, "Ett par vintage sänglampor/vägglampor från
70-talet"), a white Elidus 9830 wall lamp (retrolivet.se) and, for the arm
swinging in a can on the wall, an orange lamp on a bent brass tube
(images.auctionet.com, item 3344511). The model is a
plain mix of these, not a copy of one.
