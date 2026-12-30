# Atari 1040STF for realtime VR

The Atari ST in the case with the floppy drive in its right side (1040STF, also
the 520STFM's and 1040STFM's case), with the British keyboard and the badge
`ATARI 1040ST` with the small `F`.

- `atarist.glb`: the model, with PNG textures.
- `atarist.blend`: source scene, with a `KeyPress_Demo` ripple over the keys.

| | |
|---|---|
| Triangles | 10,327 (85 keys: 5,977, 10 function keys: 480, case: 3,854, eject button: 10, flap: 2, LEDs: 4) |
| Meshes / materials | 100 / 1 opaque (`AtariST`) and the LEDs' (`LED_Power`, `LED_Floppy`: same textures, emissive) |
| Textures | 4096 base color, 2048 normal, 2048 occlusion-roughness-metallic |
| Units | metres, real size: 470 x 292 x 60 mm, the 60 from the table with the feet |

The origin is on the table under the middle of the front edge. In the `.glb`
X is right, Y up, Z to the user; the rear is at Z = -0.292. Nothing is metal.

## Nodes

    AtariST
    ├── AtariST_Body   case, vents, badge, sockets, power switch, reset button, feet
    ├── Button_Eject   the drive's button in the right side
    ├── Drive_Flap     the dust flap, 2.5 mm behind the slot's opening
    ├── Keyboard       the plane the keys stand on, tilted 10.75 degrees
    │   ├── Key_A ...  85 keys, unrotated and unscaled
    │   └── LED_Power  green, left of the space bar's row; lit in the file
    └── Function       the ledge's plane, tilted 7.27 degrees
        ├── Key_F1 ... Key_F10
        └── LED_Floppy the drive's light under the badge; off in the file

To press a key, lower its local Y (glTF, Y up) from its rest value: by up to
0.004 (`TRAVEL` in `layout.py`) under `Keyboard`, by up to 0.002 (`F_TRAVEL`)
under `Function`. In Blender that is local Z. A pressed key keeps its skirt in
the well, above its floor.

Names under `Keyboard`: `Key_A`-`Key_Z`, `Key_0`-`Key_9`, `Key_KP_0`-`Key_KP_9`,
and `Key_` with `ESC MINUS EQUALS BACKQUOTE BACKSPACE TAB LBRACKET RBRACKET
RETURN DELETE CTRL SEMICOLON QUOTE BACKSLASH LSHIFT INTL_LEFT COMMA PERIOD
SLASH RSHIFT ALT SPACE CAPS_LOCK HELP UNDO INSERT CLR_HOME UP DOWN LEFT RIGHT
KP_LPAREN KP_RPAREN KP_DIVIDE KP_MULTIPLY KP_MINUS KP_PLUS KP_ENTER KP_PERIOD`.
On the British keyboard `BACKQUOTE` is the key right of `=` (overline and
grave), `QUOTE` has `@` and `'`, `BACKSLASH` is the `~ #` key beside Return in
the home row, under Delete, and `INTL_LEFT` the `| \` key beside the left
shift. Return is one L-shaped key over two rows, the keypad's Enter two rows
high.

The LEDs are as the A1200's: a quad each, with a material of its own name that
shares the textures. `LED_Power` has its `emissiveFactor` set, `LED_Floppy`
has none, and both have what on is in the material's `extras.emissive_on`
(green 0.25, 1, 0.05 and red 1, 0.08, 0.02). The real machine has these two
and no other.

## The drive

All in the `.glb`'s axes, metres. The disk lies flat, label up, and goes in
along -X, the shutter first.

| | |
|---|---|
| Middle of the slot's mouth | (0.235, 0.0391, -0.21825), in the plane of the side; the opening is 93.5 long in Z and 3.8 high with rounded ends, at the bottom of a recess 2 mm deep |
| Middle of a disk that is in | (0.185, 0.0391, -0.21825): 94 along X, 90 along Z, 3.3 thick, its outer edge 3 mm inside the side |
| Travel | along -X, 0.05 from the mouth's middle to in; 0.097 from where its leading edge is at the mouth |
| `Button_Eject` | origin (0.237, 0.0270, -0.2518), in the middle of its face, which stands 2 mm out of the side |
| Box around the button | (0.232, 0.0244, -0.2607) to (0.237, 0.0297, -0.2429); to take it by, (0.225, 0.018, -0.268) to (0.245, 0.036, -0.236) |
| Pressing it | along -X by up to 0.0025 (`BUTTON_TRAVEL`); its hole is 7 mm deep |
| `Drive_Flap` | a quad at X = 0.2305 that fills the opening, so that the slot is not a black bar |

The slot is a real opening, 97.5 mm deep with black walls, behind the flap.
A disk that is in has its outer end 1.5 mm in front of the flap and covers
it, so the flap need not be hidden; the disk goes through it. `verify.py` puts the disk's box in
the case and asserts that it touches no face of the body or the button, has
the case over, under, before, behind and inside of every corner, and that
its outer end is between the flap and the mouth. `render.py ... drive disk` shows a disk in it, `disk half`
one halfway.

## Rebuilding

    ./build.sh                      # atarist.blend and atarist.glb, about 4 minutes
    blender -b --python-exit-code 1 -P verify.py
    blender -b -t 5 -P render.py -- out.png three [press] [all] [leds|off] [disk [half]] [eevee] [grey] [nonormal] [s=0.75] [cam=photo_cameras.json:three]

Views: `user top three threer rear ports right drive left under keys keysr
fkeys badge vents low`, and without perspective `side leftside front back plan`.

Sizes are in `layout.py`, colours and every legend in `make_textures.py`
(fonts from `../a1200/fonts`). The case is four outlines from the side, swept
across and joined: the tray, the keyboard's slab that overhangs it, the cheek
with the function keys' ledge, and the box behind the groove. Their corners
are rounded in the outlines (`fillet`: nose 4.5 and 3 mm, ridge 2.4, groove
2.5 and 3, plates 3), and their ends by a bevel of four steps (`END_R`, 2.5;
cheek 1.8, tray 1). The three key wells, the function keys' channel, the vent
field's pocket, the cutout for the sockets in the left side, the drive's
recess in two steps, its dished scoop, slot and button hole and the rear
sockets are cut from it in four passes of cutters that do not touch one
another. The vent's 81 slanted slats are a sheet of their own in the pocket,
and go over the rounded rear edge of the top (`ROUND`) as teeth. The caps'
tops are tilted by their row (`ROW_TILT`), raised by it (`ROW_LIFT`) and flat:
their dish is in the normal map only.

The exact boolean gives up on some sizes without a word: an end bevel of 1.5
or 2 mm on the tray left an empty mesh after the left cutout. `build_atarist.py`
prints the face count after each pass and stops if the case is lost.

## Renders

`renders/photo_comparison.png` has the model beside two photos, from cameras
solved from them (`photo_cameras.json`: `three` from 16 points with 16 px RMS
of 3840, `top` from the keys' gaps and the case's corners). `overlay_three.jpg`,
`overlay_top.jpg`, `overlay_side.jpg`, `overlay_left.jpg` and `overlay_rear.jpg`
have the model's edges in magenta over the photos; the last three are over
atari-computermuseum.de's photos, which are not free, so those files are not
to be published. The rear photo is taken from above, so only its places
across are to be read.
Then `user plan side front back rear right left under keys keys_pressed fkeys
badge grey drive_disk`.

## Sources

Photos were looked at and measured, none is in the textures.

- Wikimedia Commons, `File:Atari 1040 STFM.jpg`, Ajne01, CC BY-SA 4.0: from
  above, German keys. The plan: depths, wells, key places, the gap round the
  keys (0.6-0.7 mm), vents, badge.
- Wikimedia Commons, `File:Atari 1040STf.jpg`, Bill Bertram, CC BY-SA 2.5: a
  British 1040STF from the front. Every legend, the badge, the colours.
- Wikimedia Commons, `File:Atari 1040STFM (52657232968).jpg`, Mats Peterson,
  CC BY 2.0: three-quarter with the drive. The `three` camera, colours.
- Wikimedia Commons, `File:Atari 1040ST.jpg`, Maksym Kozlenko, CC BY-SA 4.0.
- atari-computermuseum.de, the 1040ST page: square views of the right side
  (heights, radii, the drive's recess, slot and button, at 2.66 px/mm on the
  box), the left side (cutout, MIDI sockets, cartridge slot), the rear and
  the underside. All rights reserved, looked at only.
- clous.cz, gallery "Atari 1040STF": sides, rear (the slats' teeth over the
  rounded edge), underside (slots, label, feet, the recess). All rights
  reserved, looked at only.
- dunfield.classiccmp.org, the 1040ST's pictures: rear, sides, label.

Size: 470 mm wide in the published figures. The depth is given as 240 mm in
several lists, which is the 520ST's without the drive's box; the photo from
above gives 292 with the key pitch of 19.05 mm as the ruler, its solved camera
292.6, and the underside's proportion 288. The height of 60 is from the square
side photo, scaled by the depth.

## Guessed or simplified

- Heights along the profile are from one side photo and good to 1-2 mm; the
  top photo's camera leaves 3 mm at the corners. Radii are read from the side
  photo at 2.6 px/mm, so good to half a millimetre at best.
- The upright corners in plan (where a side meets the front or rear) have the
  ends' bevel and no larger radius.
- The vent's slats are solid with a dark foot; the real ones have slots
  through the case between some of them.
- The mouse and joystick sockets are in a recess of the underside that does
  not reach the side or the front (clous.cz's underside, the museum's right
  side, Peterson's three-quarter), so it is painted, as are the underside's
  screws, slots and label (its lines after the photo, the small print left out).
- The rear sockets are within 2 mm of the museum's rear photo across, their
  shapes simple. That photo is from above, so their heights are taken against
  the row of D-sub sockets and not from the table.
- Where the rear panel steps in under the box (1.5 mm), the end's bevel leaves
  a small spur at each rear corner.
- The function keys' rounded lower left corner has a radius of 3 mm by eye.
- The rows' sculpture (`ROW_LIFT`) is by eye from the side photo.
- The drive's bezel is the later one with the slanted button; the scoop's
  depth of 6.5 mm and the flap's 2.5 mm are by eye.
