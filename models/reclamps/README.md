# Four lamps for the rec room

Lamps of about 1980 for the basement of `models/recroom`: a leaded glass pendant
on a brass chain, a table lamp with a glazed body and a pleated shade, a brass
floor lamp with a linen shade, and a wall globe for the stairwell.

- `reclamps.glb`: the model, PNG textures.
- `reclamps.blend`: source scene.

| | |
|---|---|
| Triangles | 4,448: `Pendant` 958 + 616, `Table_Lamp` 898 + 336, `Floor_Lamp` 764 + 336, `Stair_Light` 240 + 300 (body + glow) |
| Meshes / materials | 8 / 1 opaque (`RecLamps`) |
| Textures | 2048 base color, 2048 normal, 2048 occlusion-roughness-metallic |
| Units | metres, real size |

## Nodes

    RecLamps                   an empty at the origin
    ├── Pendant                canopy, chain, cap and socket; origin at the ceiling, hangs to -Z
    │   └── Pendant_Glow       the leaded glass shade, both faces
    ├── Table_Lamp             walnut foot, glazed body, brass neck, harp and finial; origin under the foot
    │   └── Table_Lamp_Glow    the pleated shade, both faces
    ├── Floor_Lamp             brass base and pole with walnut turnings, harp and finial; origin under the base
    │   └── Floor_Lamp_Glow    the linen shade, both faces
    └── Stair_Light            walnut plate and brass fitter; origin at the middle of the plate's back, the wall at -Y
        └── Stair_Light_Glow   the opal globe, a closed shell

Each `*_Glow` node has its origin at the bulb's place. Nothing is scaled or turned.
There is no bulb in the file, and nothing of it is nearer a bulb's place than 30 mm.
As with `walllamp` and `windowlight` nothing is emissive: the glow nodes are what
the room lights with their lamp (`GLOWS` in a room's build), and `render.py`'s `lit`
makes them glow by their own base colour.

## How the file is laid out

The lamps stand side by side for looking at, as `STAND` in `layout.py` has them
(Blender axes): the first three 0.35 in front of a wall at y = 0, the stair light on it.

| Node | Origin in the file | Box in its own frame |
|---|---|---|
| `Pendant` | (-1.0, 0.35, 2.25) | x, y ±0.214, z -0.900..0 |
| `Table_Lamp` | (0, 0.35, 0.50), as on its end table | x, y ±0.150, z 0..0.556 |
| `Floor_Lamp` | (0.7, 0.35, 0) | x, y ±0.190, z 0..1.561 |
| `Stair_Light` | (1.3, 0, 1.30) | x, z ±0.067 (the plate ±0.062), y 0..0.159 |

A room's build takes each node with its glow and puts it at its origin in `plan.py`.

## The light

In each lamp's frame, Blender axes. The half-angles are of the cone of free light
through an opening, seen from the bulb's place; `python3 layout.py` prints them.

| Lamp | Bulb | Shade | Opening below | Opening above |
|---|---|---|---|---|
| `Pendant` | (0, 0, -0.800) | a dome 0.428 across, z -0.900..-0.678 | 0.415 across at z -0.900: 64.5° from straight down | none (the cap) |
| `Table_Lamp` | (0, 0, 0.380) | a cone, z 0.325..0.545 | 0.297 across at z 0.325: 69.7° | 0.237 across at z 0.545: 35.7° from straight up |
| `Floor_Lamp` | (0, 0, 1.450) | a cone, z 1.285..1.550 | 0.377 across at z 1.285: 48.8° | 0.297 across at z 1.550: 56.0° |
| `Stair_Light` | (0, 0.120, 0) | a globe of radius 0.067 about (0, 0.092, 0) | shines all round, the wall behind it |

The glass and the fabric let some light through: the shades glow, and a weak
light all round belongs with each of the first three.

The pendant's chain is 0.62 long, not 0.80: the rim is 0.90 and the bulb 0.80 under the
ceiling, as `PENDANT` in `recroom/plan.py` has them, and the shade is 0.22 high.

## Rebuilding

    ./build.sh                      # reclamps.blend and reclamps.glb, two minutes; needs uv for numpy and pillow
    blender -b --python-exit-code 1 -P verify.py
    blender -b -t 5 -P render.py -- out.png all|pendant|under|table|floor|shade|stair [lit] [grey] [bare]

Dimensions and profiles are in `layout.py`, colours and the glass pattern in
`make_textures.py`. The shade's leading, the pleats and the linen are painted by
position, so the unwrap may change freely.

## References

No photo was traced. The look is from the mood pictures in `recroom/` at the repo's
root (`rec1.jpg`: the leaded glass pendant over the bar and the table lamp beside the TV)
and the sizes from the brief; the pieces are generic.
