# Night light for realtime VR

A small mushroom table lamp of the 1970s: a white plastic foot and an orange
dome that glows as a whole. It stands on a shelf of the bookcase.

- `nightlight.glb`: the model, PNG textures.
- `nightlight.blend`: source scene.

| | |
|---|---|
| Triangles | 482 (shade 288, foot and cord 194) |
| Meshes / materials | 2 / 1 opaque (`NightLight`) |
| Textures | 256 base color, 256 normal (flat), 256 occlusion-roughness-metallic |
| Units | metres, real size: 178 mm high, the shade 160 mm across, the foot 120 mm |
| Bounding box | x -0.090..0.082, y -0.082..0.082, z 0..0.178 |

The origin is under the middle of the foot, on the shelf. The cord leaves the
foot to -X and ends at x = -0.09, the side of its box in `models/room/plan.py`.

## Nodes

    NightLight            the foot, its stem and the cord
    └── NightLight_Glow   the shade with the plate that shuts it below; origin at the bulb, (0, 0, 0.125)

`NightLight_Glow` is what glows when the light is on. It is a closed shell:
the dome, a 3 mm white lip and an opal plate underneath, 82 mm at its widest
and from 40 mm below its origin to 53 mm above. There is no bulb and nothing
emissive in the file; the texture has the shade as it looks unlit, orange
sRGB (232, 96, 28).

## Rebuilding

    ./build.sh                      # nightlight.blend and nightlight.glb, seconds
    blender -b --python-exit-code 1 -P verify.py
    blender -b -t 5 -P render.py -- out.png front|low|back|top [grey]

Dimensions are in `layout.py`, colors in `make_textures.py`, which needs
PIL and numpy and is run with `uv` by `build.sh`. The UVs are laid out by the
build: one strip of the atlas per turned shape, the turn along U.

## References

The profile is from shop photos found by an image search, not in the repo:
"Italian space age mushroom table lamp in orange and white plastic, 1970s"
(pamono.com, the one followed: white trumpet foot, white lip, orange dome),
"Mushroom lamp in white and orange plastic, 1970s" and "Orange space age
mushroom glass table lamp, 1970s" (vntg.com), and a Guzzini-style lamp at
auctionet.com (item 2407878).
