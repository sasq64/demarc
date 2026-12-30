# A demo party at night for realtime VR

A dark hall of brick and steel, 40 x 44 m, with some 350 tables in rows, about 1,100 small screens glowing on
them, coloured light up the walls and under the roof, and a stage with `../bigscreen` on it: 12 x 9 m, 19 m from
the seat. The seat is at a table on the crew's tower in the middle of the hall, 1.8 m up, so that the rows are seen
from above. A second seat is at a bare table of the middle block on the floor, 13.5 m from the screen (`FLOOR_SEAT`).
Nobody is there. minimarc draws it from `party.pack`: see "For minimarc" below.

- `party.glb`: the whole hall, PNG textures, with a second UV set for the lightmaps. The big screen and the C64
  are not in it.
- `textures/party_light_wash.png`, `party_light_screens.png`, `party_light_big.png`: the baked light.
- `party.pack`: what minimarc embeds, written by `pack_party.py`.
- `party.blend`: the same with its lights, and the big screen and a C64 in the collection `Props`.
- `plan.py`: where everything is. `swatches.py`: where each surface is in the atlases.

| | |
|---|---|
| Triangles | 69,196: structure 4,930, tables 12,170, chairs 28,184, what is on the tables 21,430, what glows 2,462, floor, walls, roof and deck 20 |
| Meshes / materials | 9 / 6: `floor`, `brick` and `roof` tile, `gear` is an atlas of everything else that is lit, `desk` is the seat's table and the tower's deck, `glow` is what shines |
| Textures | 2048 base colour, normal and ORM for all but `roof` (1024); `glow` has a base colour only, which is also what it emits |
| Lightmaps | three of 2048, shared by all lit meshes; a texel is 4.5 cm on the floor, 3 cm on a table, 1.5 cm near the seat |
| Units | metres; the origin is the middle of the floor, the eaves are at 14 m and the ridge at 18 |

The nodes: `Floor`, `Walls`, `Roof`, `Structure` (columns, trusses, stage, cloth, speakers, lamps, banners, the
tower), `Tower` (its deck and the seat's table top), `Tables`, `Chairs`, `Gear` (what stands on the tables) and
`Glow` (screens, signs, LEDs and the lamps' lenses).

## Light

Every mesh but `Glow` has `TEXCOORD_1` into the lightmaps, each with its bounces, sRGB with 1.0 being 4.0
(`LIGHT_MAX`):

    color = base_color * 4.0 * (wash * to_linear(wash_map) + screens * to_linear(screens_map)
                                + picture * to_linear(big_map))

- `wash` is the house's coloured light (`WASH` in `plan.py`, 48 spots): 0 is the hall during a compo, lit by the
  screens alone.
- `screens` is the light of everything in `Glow`. That is drawn unlit, at its texture's colour, but shines eight
  times as bright in the bake (`GLOW` in `build_party.py`): a camera that shows a dark hall has its screens blown out.
- `big` is the hall lit by the big screen all white, at the brightness of its picture: multiply it by the
  picture's mean colour. It is weak, as it would be.

`Chairs` and `Gear` have no texels of their own: a chair takes the floor's light and a monitor its table's, a
little outside its own shadow (`use` in `build_party.py`). `Structure`, `Tables` and the rest have islands laid
out by the build itself (`lay_out`), each a flat projection, so nothing is unwrapped by Blender.

## Changing it

All of it is made by `build_party.py`: there are no parts in other directories but the big screen. Sizes and
places are in `plan.py`; what a seat has on its table is drawn at random with a fixed seed (`setup`).

    ./build.sh textures             # paint the textures, then build and bake: 13 minutes
    ./build.sh                      # party.blend, party.glb and the three lightmaps
    ./build.sh nobake               # without the lightmaps, seconds; needs the size of the last bake if not 2048
    ./build.sh size=1024 samples=32 # a trial bake, 40 seconds
    ./build.sh only=wash            # one of wash, screens, big
    blender -b --python-exit-code 1 -P verify.py
    blender -b -t 8 -P render.py -- out.png seat realtime [wash=0]   # as an engine draws it, seconds
    blender -b -t 8 -P render.py -- out.png seat [ev=1.5] [haze=0.004]   # Cycles with the lights, a minute

Views: `seat`, `screen`, `left`, `right`, `behind`, `down`, `floor`, `table`, `balcony`, `arena`, `tower`,
`stage`, `rev18`, `assembly`, `top`. `renders/` has both kinds, and `compare_*.png` beside the photos.

Anything that moves geometry lays the lightmap out anew and needs the bake. A new surface in an atlas needs a
cell in `swatches.py` and its picture in `make_textures.py`.

## For minimarc

The settings' Location chooses the room or one of the seats here (`settings::Location`); in mixed reality it is
always the room. After a build:

    uv run --no-project --with astc-encoder-py --with numpy --with pillow python pack_party.py   # party.pack, 31 MB

- `party.pack` is a room's pack (`../room/pack_room.py`) with these differences: a surface for each node, whose
  indices count from its `base`; one lightmap, `wash` and `screens` together, whose alpha is the root of `big`'s
  light, which the shader multiplies by the picture's mean colour (`hall` in `scene.wgsl`), so no vertex is lit by
  the screen; `shapes` for the tower's seat and `seats` for the others, each with `at`, where the mesh is from there,
  and `sky`, the light on its table, which what stands on it is lit by.
- Another seat: a bare table in `build_party.py`, its place in `plan.py`, its shapes in `pack_party.py`, a
  `Location`, and a `bigscreen` for it in `../objects.py`.
- What is there of `../objects.py` is what has `party`: not the books or the monitors. Nothing is kept where it
  was left.
- The seat's table is where the room's desk is from the eyes: its top 0.46 m below them, its edge 0.48 m ahead
  (`DESK` in `plan.py`), and bare, so `objects.json`'s keyboards, mouse and joystick stand on it as they are.
  `plan.scene` gives a point in the scene's axes. The table is 1.8 m wide and 0.8 deep.
- The big screen is `../bigscreen`, in the monitor's slot and not carried (`bigscreen` in `../objects.py`): a
  monitor 43.6 times its size, with its picture's middle at `SCREEN` in `plan.py`, 19.4 m ahead and 4.5 m above the
  tower's eyes, 35 degrees wide. The sound is as much louder.
- There is no desk lamp, and no switch: `wash` could be turned off by one.
- Not seen in a headset. On the desktop a frame takes 1 ms and loading 9 s in an unoptimized build; where that
  goes has not been measured.

## Differences from a real one

- No people, bags, cables or smoke; `haze` in `render.py` adds smoke to a Cycles render only.
- Every table has the same height and size, and all rows run across the hall.
- The tower is higher and barer than a party's, for the view.
- Small screens show stills.

## References

The user's photos in `bigscreen/` at the repo's root: Revision (the E-Werk in Saarbrücken) for the hall, its
light and the screen in its truss, Assembly for the rows of screens in the dark. None are included. The banners
and the pictures on the screens are made up in `make_textures.py`.
