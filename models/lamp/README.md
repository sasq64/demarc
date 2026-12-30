# Spring-balanced desk lamp for realtime VR

A red enamel architect's lamp of the Luxo L-1 kind, on a round weighted base.

- `lamp.glb`: the model, PNG textures.
- `lamp.blend`: source scene.

| | |
|---|---|
| Triangles | 5,712 (shade 2,356, base 1,080, lower arm 1,080, upper arm 756, bulb 440) |
| Meshes / materials | 5 / 1 opaque (`lamp`) + 1 emissive, untextured (`bulb`) |
| Textures | 1024 base color, 1024 normal, 1024 occlusion-roughness-metallic |
| Units | metres, 0.8 of a real L-1: 360 mm arms, 190 mm base, 153 mm shade |
| Bounding box | x -0.101..0.313, y -0.313..0.117, z 0..0.575 |

The origin is under the middle of the base, on the desk. The lamp reaches to
+X and -Y (Blender axes), as `models/room/plan.py` wants it.

## Nodes

    Lamp
    └── Base              turned -45° about the vertical: turn it to swivel the lamp
        └── Arm_Lower     origin at the base pivot
            └── Arm_Upper     origin at the elbow
                └── Shade     origin at the shade pivot
                    └── Bulb  origin at the bulb's centre

The three joints hinge about their node's local Z in glTF (local Y in
Blender). The base bracket stays with `Base` and the elbow bracket with
`Arm_Lower`; springs and cable do not follow a new pose.

The vent slots are real holes, so the bulb shows through them.

## The light

In the lamp's frame, Blender axes, rest pose:

| | |
|---|---|
| Bulb centre | (0.229, -0.229, 0.471) |
| Shade axis | (0.195, -0.195, -0.961), 16° off straight down |
| Where the axis meets the desk | (0.324, -0.324, 0) |
| Opening half-angle, from the bulb's centre | 58° |
| Centre of the opening | 0.42 m above the desk |

In the `Shade` node the axis is local -Z (Blender) and the bulb is the `Bulb`
node's origin. The `bulb` material is the colour a lit lamp shows on a screen,
linear (1.0, 0.76, 0.43); a 2700 K light itself is nearer (1.0, 0.39, 0.10).

## Rebuilding

    ./build.sh                      # lamp.blend and lamp.glb
    blender -b --python-exit-code 1 -P verify.py
    blender -b -t 5 -P render.py -- out.png side|seat|back|shade|under|pivot|elbow|base|top [night] [eevee]

Dimensions and the rest pose are in `layout.py`, colors in `make_textures.py`.
`python3 layout.py` prints the light's numbers.

## References

Proportions and details from Wikimedia Commons photos: "Architect lamps"
(red lamps on round bases), "Old desk lamp in Tuntorp" and "Slits in a desk
lamp in Tuntorp" (shade, slots, shade joint), "Two balanced-arm lamps"
(brackets, inside of the shade) and "Utbalanseringsmekanism för ledarmatur"
(where the springs pull). The photos are not in the repo.
