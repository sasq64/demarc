# An 80s boy's room for realtime VR

A Swedish bedroom at night, around the desk where the C64 and the 1084 stand: a
pine desk, a Luxo lamp, a made bed, a window onto a street under sodium lamps,
a bookcase, an orange lamp hanging in the window, a wall lamp by the bed, a nightstand under it, and ten posters that are filled from
`posters/`.

- `room.glb`: the whole room, PNG textures, with a second UV set for the
  lightmaps. The C64, the 1084, the cassette player and the books are not in it.
- `textures/room_light_{lamp,street,read,night}.png`: the baked light, one grey map a light.
- `room.blend`: the same with its lights, and the C64, the 1084, the cassette
  player and the books in the collection `Props`.
- `room.pack`: what minimarc embeds, written by `pack_room.py` (needs
  `pip install astc-encoder-py`). Run it after every build.
- `plan.py`: where everything is.

| | |
|---|---|
| Triangles | 32,586: shell 2,226, posters 860, nightstand 2,475, desk 2,662, lamp 5,712, bed 11,159, window 4,048, street 927, bookcase 482, shelf 282, wall lamp 1,293, window light 460 |
| Meshes / materials | 49 / 16 |
| Textures | 2048 base colour, normal and ORM for desk, bed, window, bookcase and paint; 1024 for the lamp; tiling 1024 for wallpaper and floor; 4096 posters; 1024 street with a 512 emissive |
| Lightmaps | four grey ones of 2048, one a light, shared by all lit meshes |
| Units | metres; the room is 3.0 x 3.6 x 2.4, its origin the middle of the floor |

The parts are built in their own directories, each with a README: `../desk`,
`../lamp`, `../bed`, `../window`, `../bookcase`, `../shelf`, `../walllamp`, `../windowlight`, `../nightstand`, and the shell and
posters here (`SHELL.md`). `../books` and `../boombox` can be moved.

## Light

Every mesh but those with the materials `glass`, `street` and `bulb` has
`TEXCOORD_1` into the lightmaps, one for each light with its bounces: the desk lamp (`lamp`), the street lamp
through the window (`street`), the wall lamp by the bed (`read`)
and the lamp that hangs in the window, which lights the bookcase (`night`). A map is grey, so that an engine can keep each in one channel
of a texture: it holds how much of the light there is, as sRGB, 1.0 being 4.0 (`LIGHT_MAX`), and the
colour is the light's own, `LIGHT_COLORS` in `plan.py`. What the light picks up from the pine in its bounces is lost.

    color = base_color * 4.0 * sum(on[i] * LIGHT_COLORS[i] * to_linear(map[i]))

The wall lamp's bulb (`WallLamp_Glow`) and the window light's shade (`WindowLight_Glow`) are lit
meshes like the rest; their own light's map is bright on them (`GLOWS` in `build_room.py`), so they glow
when it is on and need nothing else.

The bake makes every island of the lightmap at least four texels across, smooths the light
within the thin ones (a skirting board, a curtain rod: too small for the denoiser, which left
them blotched), evens it out where islands meet on a round thing (`seams.py`: a lamp's shade was lit in stripes)
and fills the gaps between islands for the sake of the smaller mip levels.

The drawers of the desk and the nightstand slide (`DRAWERS` in `plan.py`). A drawer's inside faces have the light of
when it alone is pulled out all the way, everything else that of all drawers shut: the bake of each light is done once
shut and once more for each drawer by itself, and the two are joined by face (`inside_faces` in `build_room.py`). So
a drawer that is out throws no shadow, and its front keeps the light it had when shut.

Each `on` is 1 or 0. The material `street`
is drawn unlit, `bulb` shines by itself and should follow `lamp`. The C64, the
1084, the cassette player and the books throw no shadow in the lightmaps, as they can be moved, and the
screen's light is left to the engine.

The lights of `room.blend`, for whoever wants them live: the lamp's bulb is at
(0.449, 1.391, 1.191), shining to (0.195, -0.195, -0.961) in a cone of 116
degrees; the street lamp is at (3.4, 13.8, 2.8), the wall lamp's bulb at
(-0.58, -1.40, 1.482) and the window light's at (-0.60, 1.60, 1.57). Blender axes, Z up.

## Posters

Put pictures (png, jpg, webp) in `posters/` and run

    ./build_shell.sh posters
    ./build.sh nobake

Each goes to the free slot nearest its shape and is cropped to cover it. Slots
without a picture are blank paper. `posters.json` has each slot's rectangle in
the atlas, for swapping one at run time. The lightmaps do not change.

## Rebuilding

    ./build.sh                      # room.blend, room.glb and the lightmaps, 32 minutes; 15 with THREADS=40
    ./build.sh nobake               # without the lightmaps, seconds
    ./build.sh only=street,night    # only those lightmaps, when nothing else has changed
    blender -b --python-exit-code 1 -P verify.py
    blender -b -t 5 -P render.py -- out.png seat [realtime] [lamp=0] [street=0] [read=0] [night=0] [open=1]

Views: `seat`, `read`, `screen`, `left`, `door`, `bed`, `window`, `corner`, `desk`, `nightstand`, `drawers`.
`open` draws the drawers out by that share of their way.
`realtime` draws `room.glb` as an engine would, base colour times lightmaps.
`renders/` has both kinds.
