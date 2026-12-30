# Commodore 1950 for realtime VR

The 14" multisync colour monitor sold with the Amiga 3000, a rebadged AOC CM-314,
as the European 1950-B. It stands on its tilt and swivel base, which is part of
the shell, level and facing ahead.

- `1950.glb`: PNG textures.
- `1950.blend`: source scene, textures in `textures/`.

| | |
|---|---|
| Triangles | 3,728 |
| Nodes | `Monitor` (the shell, its power LED as a second, emissive material), `Screen`, `Glass` |
| Textures | 4096 base color, 2048 normal, 2048 occlusion-roughness-metallic |
| Units | metres, real size: 370 x 360 x 385 mm, the cable's grommet 6 mm more |

The origin is the middle of the picture, 266 x 199.5 mm with 11 mm corners, 210 mm above the table
and 16 mm behind the front face.
`Glass` is a flat pane 4 mm in front of `Screen`. minimarc leaves both out and
draws its own picture and glass there.

## What it is like

- A front section 138 mm deep, the full 370 x 312 mm, whose first 50 mm are the
  front shell (a seam runs around it); from 95 mm on it belongs to the back shell,
  with the bottom corners cut and a slight taper. Behind it the back steps in by 8 mm and
  down by 13 mm to a ledge with two clips, drops over a row of slots, and slopes
  to the rear face, 336 x 234 mm. The slope has a grid of holes.
- The controls are behind a door on the right side, in a panel with two green
  windows, `TEXT` and `TTL`. The front has only the power button in the strip
  under the groove, its sign and LED, and the legend for the colour switch that
  is under the strip (`GRA A 64 16 8` over `TEXT N` and three squares).
- The grey frame around the tube is 311 x 241 mm with 5 mm corners, in a groove:
  a flat band 9 mm wide, then a slope 8 mm deep to an opening of 274 x 202 mm
  with 12 mm corners. The front face's edge has a radius of about 7 mm.
- The badge is a grey plate at the lower left: the C= mark, `Commodore` and `1950` in white.
- On the rear: the rating label, the `TTL`/`ANALOG` switch, the mains inlet, the
  signal cable's grommet in a recessed plate, and a recess along the bottom with stickers.
- The base is a plate 292 x 320 x 20 mm with a round turret.

It is told from its relatives by the door on the side and the legend on the
front: the 1960 and 1942 have their controls behind a flap under the screen,
the 1940 and 1942 have speakers beside the screen, and the 1930 has a ribbed side.

## Differences from the real one

- The picture is 4:3 and flat. The real tube bulges and its corners look rounder.
- Holes, slots, screws, the door and the panel on the side are painted, with normals.
- The door does not open; what is behind it is not there.
- No cables. The serial number is made up, and unit-specific stickers are left out.
- The base's depth and how far it reaches forward are estimates: no photo shows
  it level under a level monitor.
- The left side and the underside were not seen in any photo and are plain.

## Rebuilding

    ./build.sh                      # 1950.blend and 1950.glb
    blender -b --python-exit-code 1 -P verify.py
    blender -b -P render.py -- out.png user [on picture.png] [s=0.5]

Dimensions are in `layout.py`, colors and lettering in `make_textures.py`.

## References

Not included. Sizes are the service manual's (370 x 360 x 385 mm, 13 kg; AOC CM-314,
archive.org `manual_1950_SM_COMMODORE_EN`); the rest is measured from photos on
commodore-info.com (Richard Lagendijk), gona.mactar.hu (eBay sellers arcadecollecting
and boorowa), bigbookofamigahardware.com, kennettclassic.com and vintagecomputer.net,
and Commodore's German leaflet for the 1930 and 1950 (archive.org).
`photo_cameras.json` holds the cameras for three of them, for `render.py`'s views
`R` (right three-quarter), `B` (rear) and `F` (front); `tilt` and `swivel` are how
the base stood under the monitor in each.
