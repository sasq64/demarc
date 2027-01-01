# Atari 800XL for realtime VR

The home computer of 1983, as the PAL machine: a TV socket and no channel switch.

- `atari800xl.glb`: the model, with PNG textures.
- `atari800xl.blend`: source scene, with a `KeyPress_Demo` ripple over the keys.

| | |
|---|---|
| Triangles | 7,074 (57 keys: 4,674, 5 console keys: 90, case: 2,202, rocker: 10, LED: 98) |
| Meshes / materials | 65 / 1 opaque (`Atari800XL`) and the LED's (`LED_Power`, same textures, emissive) |
| Textures | 4096 base color, 2048 normal, 2048 occlusion-roughness-metallic |
| Units | metres, real size: 375 x 218 x 60 mm, the 60 from the table with the feet; the keys reach 64 mm |

The origin is on the table under the middle of the front edge, as the C64's.

## Nodes

    Atari800XL
    ├── Atari800XL_Body   case, cartridge door, badge, sockets, bus cover, the two fixed metal blocks, feet
    ├── LED_Power         2 mm across the radius, nearly flush in its dark red window; lit in the file, by its own material's emissive factor
    ├── Power_Switch      the rocker in the rear, off in the file: turn it by `ROCKER_TURN` in `layout.py` about X for on
    ├── Keyboard          the plane the keys stand on, tilted 9.5 degrees
    │   └── Key_A ...     57 keys, unrotated and unscaled
    └── Console           the bezel's plane, tilted 11.75 degrees
        └── Key_RESET, Key_OPTION, Key_SELECT, Key_START, Key_HELP

To press a key, lower its local Y (glTF, Y up) from its rest value: by up to
0.0035 (`TRAVEL` in `layout.py`) under `Keyboard`, by up to 0.0015
(`CONSOLE_TRAVEL`) under `Console`. In Blender that is local Z. A pressed key
keeps its skirt inside the well, 1 mm above its floor, and a console key ends
0.3 mm under the bezel.

Names under `Keyboard`: `Key_0`-`Key_9`, `Key_A`-`Key_Z`, `Key_ESC`, `Key_LESS`
(CLEAR), `Key_GREATER` (INSERT), `Key_DELETE`, `Key_BREAK`, `Key_TAB`,
`Key_MINUS`, `Key_EQUALS`, `Key_RETURN`, `Key_CONTROL`, `Key_SEMICOLON`,
`Key_PLUS`, `Key_ASTERISK`, `Key_CAPS`, `Key_LSHIFT`, `Key_COMMA`,
`Key_PERIOD`, `Key_SLASH`, `Key_RSHIFT`, `Key_INVERSE`, `Key_SPACE`.

Metal in the texture, on faces of their own: the five console keys and the
two fixed blocks at the ends of their row, the cartridge door's two flaps and
the badge, whose lettering is metal too. Sockets and pins are not.

## Rebuilding

    ./build.sh                      # atari800xl.blend and atari800xl.glb, about 4 minutes
    blender -b --python-exit-code 1 -P verify.py
    blender -b -t 5 -P render.py -- out.png three [on] [press] [all] [eevee] [grey] [nonormal] [s=0.75] [cam=photo_cameras.json:evan]

Views: `top three evan rear ports switch right under keys keysr console badge door
corner low`, and without perspective `side front back plan`.

Sizes are in `layout.py`, colours and every legend in `make_textures.py`. The
case is one outline from the side, swept across; the last section at each end
is that outline inset by 5 mm, which makes the chamfer round the ends. The key
well, the console keys' channel, the door's recess, the 65 slots, the rear
panel and the sockets are cut from it, in three passes of cutters that do not
touch one another. The keys stand on a plane 2.25 degrees flatter than the
bezel, and the caps' tops are tilted by their row (`ROW_TILT`). The tops are
flat: their dish (`DISH`) is in the normal map only, as rings of faces showed
as an X. The brown shell reaches `SIDE_BAND` down the ends, in the texture.
The label strip is a slab 0.5 mm proud of the bezel.
Moulded names, the joint of the two shells, pins, and all of the underside
but the feet are in the textures.

## Renders

`renders/photo_comparison.png` has the four photos beside the model, the first
from the photo's solved camera. `three_photo_camera`, `plan`, `side` and `back`
are its parts; `overlay_side` and `overlay_three` have the model's edges (magenta)
and the brown shell's lower edge (yellow) drawn over the photos; `front`, `keys`, `keys_pressed`, `console`, `badge`, `rear`, `right`,
`under` and `three_grey` are the other views.

## References

Wikimedia Commons, all CC BY-SA (`https://commons.wikimedia.org/wiki/File:<name>`):

- Multicherry, `Atari_800XL_top_(72RHA_AT8489594_I-474)_-_retouched.jpg` and its
  companions from behind (with the parallel bus cover) and of the joystick
  ports, CC BY-SA 4.0: square views from above,
  behind and the right, from which every size was read. Their scales agree to
  0.1 % with 375 x 218 mm, and the keys' pitch comes out as 19.05 mm.
- Evan-Amos, `Atari-800XL.jpg` and `Atari-800XL-Back.jpg`, CC BY-SA 3.0: the
  three-quarter views. `photo_cameras.json` has the first one's camera, solved
  from 15 points of the model (1.2 mm RMS); `renders/photo_comparison.png`
  shows the photos beside the model.
- Ajne01, `Atari 800XL top view.jpg`, CC BY-SA 4.0, and others of the category
  "Atari 800XL", for colours.

The width and depth are those of an owner's measurement on AtariAge (370 x 215
mm, later corrected by 5 mm) and World of Spectrum's 380 x 220 mm, between
which 375 x 218 mm lies; the heights are from the side photo at that scale.

Legends use TeX Gyre Heros, regular, bold and bold condensed, from
`../a1200/fonts` (GUST Font License). The Fuji mark on the underside is drawn
from shapes.

Guessed, as no photo showed it: all of the underside (feet, screws, slots and
the label with its serial number), how deep the wells, slots and sockets are,
the left end (taken as the right one without the controller panel), and the
tilt of each row's caps, read from one side view. The LED is modelled lit. The
label strip stops at the front edge; on the machine it wraps over it. The
front edge of the brown shell is 31 mm up, from the side photo; in the
three-quarter photo the solved camera puts it some 3 mm higher, and the
shells' joint on the front 1.5 mm higher, which is within what that camera
can tell so far from the points it was solved with.
