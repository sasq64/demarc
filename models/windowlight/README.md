# Window light for realtime VR

A pendant lamp of the 1970s that hangs in the window: a glossy orange glass
cylinder on a white cord from a white ceiling canopy. The shade glows as a whole.

- `windowlight.glb`: the model, PNG textures.
- `windowlight.blend`: source scene.

| | |
|---|---|
| Triangles | 460 (shade 224, canopy, grip, cord and collar 236) |
| Meshes / materials | 2 / 1 opaque (`WindowLight`) |
| Textures | 256 base color, 256 normal (flat), 256 occlusion-roughness-metallic |
| Units | metres, real size: 950 mm from the ceiling to the rim, the shade 100 mm across and 275 mm high, the canopy 100 mm across and 20 mm high, the cord 5 mm |
| Bounding box | x -0.050..0.050, y -0.050..0.050, z -0.950..0 |

The origin is on the ceiling, over the lamp's middle: the canopy's top is at
z = 0 and everything hangs to -Z, inside `WINDOW_LIGHT` in `models/room/plan.py`.

## Nodes

    WindowLight            the canopy, the cord grip, the cord and the collar on the shade
    └── WindowLight_Glow   the shade with the plate that shuts it; origin at the bulb, (0, 0, -0.83)

`WindowLight_Glow` is what glows when the light is on. It is a closed shell:
the outer wall from z = -0.95 to -0.675 with an 8 mm shoulder to the flat top,
the 3 mm rim, the inner wall and an opal plate 40 mm above the rim, so that
nothing is seen through it from below with back faces culled. It stays inside
`WINDOW_SHADE`. There is no bulb and nothing emissive in the file; the texture
has the glass as it looks unlit, orange sRGB (232, 96, 28) at roughness 0.15,
the inside and the plate opal white, the other parts white at 0.4.

## Rebuilding

    ./build.sh                      # windowlight.blend and windowlight.glb, seconds
    blender -b --python-exit-code 1 -P verify.py
    blender -b -t 5 -P render.py -- out.png front|low|top [grey] [s=0.5]

`front` is the whole lamp as in the reference, `low` looks up into the shade as
someone seated 2 m away does, `top` is the canopy and its grip.

Dimensions are in `layout.py`, colors in `make_textures.py`, which needs
PIL and numpy and is run with `uv` by `build.sh`. The UVs are laid out by the
build: one strip of the atlas per turned shape, the turn along U.

## Reference

`window_light.png` in the repository's root: the shade's proportions (1 to
2.75), the shoulder, the collar and the canopy are from it. Its cord is shorter:
here the drop is set by the room, 0.95 m from the ceiling to the rim.
