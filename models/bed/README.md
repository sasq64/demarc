# Pine bed for realtime VR

- `bed.glb`: the model with PNG textures.
- `bed.blend`: the same scene, textures linked from `textures/`.

| | |
|---|---|
| Triangles | 11,159 (duvet and mattress: 7,386, pillows: 1,509 + 1,508, frame: 756) |
| Meshes / materials | 4 / 1 opaque |
| Textures | 2048 base color, 2048 normal, 2048 occlusion-roughness-metallic |
| Units | metres, real size: 0.97 x 2.08 x 0.90, mattress 0.90 x 2.00 |

## Nodes

    Bed                   origin on the floor, middle of plan.BED's box
    ├── Bed_Frame         posts, rails, slats, head and foot ends
    ├── Mattress_Bedding  mattress and duvet
    ├── Pillow_1          leans on the headboard
    └── Pillow_2          lies in front of it

The head is at -Y and the -X side stands against a wall (Blender axes). The
duvet hangs on +X only. Pillows can be moved; the duvet's occlusion has their
shadow baked in.

## Rebuilding

    ./build.sh [workdir]            # bed.blend and bed.glb, about five minutes
    SKIP_SIM=1 ./build.sh workdir   # keep the simulated cloth in workdir
    blender -b --python-exit-code 1 -P verify.py
    blender -b -t 5 -P render.py -- out.png room [eevee] [lamp]

`build_bed.py sim` drops a sheet on the mattress with Blender's cloth solver,
gives it the thickness of a duvet, and blows up and settles the two pillows.
`geo` resamples the cloth to the triangle budget, builds the frame, and bakes
the normals and occlusion of the full cloth. `make_textures.py` paints the
stripes, the pine and the fine wrinkles around those bakes.

Dimensions and the atlas layout are in `layout.py`, colours in
`make_textures.py`.

## References

Wikimedia Commons: "Bed with Duvet", "Trundle bed", "Cama de solteiro" (slatted
base), "An average white pillow", "Pillows on a hotel bed", "Museumswohnung
GGH, Schlafzimmer 05", "Kissenbezug mit farbigen Streifen".
`renders/photo_comparison.jpg` shows three of them next to the model.
