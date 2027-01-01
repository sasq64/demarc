# Painting with a picture light for realtime VR

A large landscape in oils, a mountain lake, in a whitewashed moulded frame with a pale gilt bead, 1800 x 1100 x 50 mm,
and a brass picture light on the frame's top. It hangs on the rec room's north wall (`PAINTING` in
`../recroom/plan.py`). The picture is cool and light on purpose: the room is walnut, pine and rust carpet, and what
the picture throws back cools its light.

- `painting.glb`: the model, PNG textures.
- `painting.blend`: source scene.

| | |
|---|---|
| Triangles | 534 (the tube 20) |
| Meshes / materials | 2 / 1 opaque (`Painting`) |
| Textures | 2048 base colour, normal, occlusion-roughness-metallic |
| Units | metres, real size |
| Bounding box | x -0.90..0.90, y -0.18..0, z -0.55..0.698; the frame alone y -0.05..0, z -0.55..0.55 |

The origin is the middle of the frame's back, on the wall; the wall is at +Y and all of it reaches to -Y (Blender
axes). The visible canvas is 1660 x 960, 24 mm off the wall, with vertices every 0.28 by 0.32 m for the light.

## Nodes

    Painting               frame, canvas, and the lamp's plate, arm and hood
    └── Painting_Glow      the opal tube alone, origin at its middle

No emissive material: the tube is near-white in the texture and is for the room's `GLOWS`. The brass (hood outside,
rim, arm, plate) has metallic faces and texels of its own; the hood is white inside.

## The picture

`make_textures.py` paints it from noise and brush strokes alone, with a fixed seed; no photo or artwork is read.
`target()` lays out the motif (sky and clouds, two ranges, the far shore, the lake as a drawn-out mirror of what is
over it, spruces on the near banks), `strokes()` lays it down in some 180,000 strokes, wide first and thick lights last,
which also gives the relief for the normal map, and `glaze()` brings its mean to sRGB (127, 167, 194). It fills
85.6% of the atlas in one chart, 1.2 by 1.8 texels a mm. `verify.py` holds the mean within 20 of that, the dark
share (luma under 80) under a fifth (it is a tenth) and warm texels under 2%.

    uv run --no-project --with pillow --with numpy --with scipy python -B make_textures.py picture.png   # also writes the picture alone

## The light

In the painting's frame, Blender axes, metres:

| | |
|---|---|
| Tube's middle (`Painting_Glow`) | (0, -0.160, 0.660): 0.16 off the wall, 0.11 over the frame |
| Tube | 0.30 long along X, 16 mm across |
| Hood | a half cylinder 0.45 long, 40 mm across, around the tube |
| Hood opens to | (0, 0.4226, -0.9063): 25° from straight down, toward the wall |
| Opening half-angle | 90° across, cut off by the hood's ends along X |

`python3 layout.py` prints the first and the fourth. From the tube's middle the whole canvas is seen but its top 2 cm,
which the frame shades.

## Rebuilding

    ./build.sh                      # a minute: painting.blend and painting.glb; needs uv for numpy, pillow and scipy
    blender -b --python-exit-code 1 -P verify.py
    blender -b -t 5 -P render.py -- out.png front|three|corner|lamp|under [lit] [grey] [nonormal]

Dimensions and the atlas are in `layout.py`, colours in `make_textures.py`.

## References

None copied. The motif is the common one of such pictures, and the lamp a plain brass picture light of the time with
one arm; both from memory.
