# A party's big screen for realtime VR

A front projection screen of 12 x 9 m in a black frame, hung in a goalpost of 40 cm box truss: the screen of
`../party`. Not in minimarc yet.

- `bigscreen.glb`: PNG textures, two nodes.
- `bigscreen.blend`: the source scene, textures in `textures/`.

| | |
|---|---|
| Triangles | 3,214 |
| Nodes | `Bigscreen` (frame, truss, plates, straps) and `Screen` (the picture's plane, untextured) |
| Materials | `bigscreen`, and `Screen` for the picture |
| Textures | 1024 base colour, normal and occlusion-roughness-metallic: aluminium, black cloth, steel and strap, a quarter each |
| Units | metres, real size: 14.1 x 0.9 x 11.8 m |

The origin is the middle of the picture, which is 4:3 as minimarc's and faces -Y in Blender (+Z in the `.glb`).
The stage it stands on is 6.3 m below that (`FLOOR` in `layout.py`). The frame has no back: the opening is open,
as the app draws its picture in the hole, and `verify.py` checks that.

## Differences from a real one

- 4:3, where a party's screen is 16:9: the machines that minimarc plays are 4:3.
- No projector's shadow, no cloth's folds, and the truss has no couplers or base weights.

## Rebuilding

    ./build.sh                      # textures, bigscreen.blend and bigscreen.glb, seconds
    blender -b --python-exit-code 1 -P verify.py
    blender -b -t 5 -P render.py -- out.png front|side|corner [picture.png]

Sizes are in `layout.py`. The reference photos are the user's, in `bigscreen/` at the repo's root (Revision and
Assembly parties); none are included here.
