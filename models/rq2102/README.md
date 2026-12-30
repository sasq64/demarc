# Panasonic RQ-2102 "Slim Line" cassette recorder

The flat black mono recorder of the 1990s: a ribbed silver speaker grille, a tape counter, a smoked door over the
cassette, a silver name strip and six piano keys at the front, with a carry handle that slides out under them.
`rq2102.glb` (PNG textures) and `rq2102.blend`, built by script.

| | |
|---|---|
| Size | 140 wide, 251 deep (260.5 with the handle's bar, which stands 9 mm out of the front), 52 high, mm |
| Triangles | 2,776 of 6,000: `Body` 1,686, `Lid` 272 (14 of them the clear pane), six keys of 32, `Volume` 572, `Handle` 54 |
| Textures | base colour, normal and occlusion-roughness-metallic, 2048 each; occlusion baked into R |

Metres, real size. In Blender X is to the right, Y to the back and Z up; the origin is on the table under the middle of
the 140 x 251 body. The keys are at -Y, which is +Z in the `.glb`. In minimarc it is there with the Spectrum: `recorder_zone` in
`objects.py` has the cassette's way in, from the numbers below.

## Nodes

All are children of the root `Recorder`, none scaled. Places are in mm in Blender's axes, as `layout.py` has them;
a turn "about X" is about the node's own X, which is also the `.glb`'s X.

| Node | Origin (x, y, z) | How it moves |
|---|---|---|
| `Body` | 0, 0, 0 | not at all: case, grille, the well under the door, the keys' bay, feet |
| `Lid` | 0, -4, 49.5: the hinge, its rear lower edge | opens by turning **-35° about X** (`LID_OPEN`), the front edge going up to 96 mm over the table. Clip `Lid_Open`, half a second. Two primitives: the door in `rq2102`, the pane in `window` |
| `Key_Rec`, `Key_Play`, `Key_Rew`, `Key_FF`, `Key_Stop`, `Key_Pause` | x -40.7, -23.2, -5.7, 11.8, 29.3, 46.8; y -101.8; z 44: the middle of the key's rear lower edge | pressed by turning **+12° about X** (`KEY_PRESS`): the front edge goes down 4.4 mm, and the front face's lower edge stops 1 mm over the ledge. Left to right as on the real one: RECORD, PLAY, REW/REV, FF/CUE, STOP/EJECT, PAUSE |
| `Volume` | -45.8, -41, 15.5: the wheel's axle, inside the case; its ribbed edge stands 2.3 mm out of the left side's panel over 20 mm | turns about its own Z (the `.glb`'s Y), 270° from MIN to MAX (`VOLUME_TURN`, guessed); MAX is towards the keys |
| `Handle` | 0, -125.5, 25.5 | slides out along -Y by up to 55 mm (`HANDLE_OUT`): the grip, and behind it two rails that show when it is out |
| `Tape_Slot` | 0, -40, 35 | an empty, no turn: put the root of `models/media/cassette.glb` here. The cassette lies label up with its open edge (the heads' end) to the keys |

There is no light on the real one, so no `LED_*`.

**The cassette.** It lies in the well under the door, on the lips of the four brackets of the door's holder, 2.5 mm under the door, and its own
window is under the pane. It follows the door: with the door at angle `a`, the cassette is turned by `a` about the
hinge (the line y -4, z 50) as well. To take it out, open the door fully and slide the cassette along the door's
plane towards the keys, the door's own -Y, by 75 mm (`TAPE_OUT`); putting it in is the same backwards. In
`render.py`: `open tape=0..1`. `verify.py` walks both parts of the way in 14 steps each and checks the body, the
rails and the lips. The cassette of `models/media` (100.4 x 63.8 x 12.05) fits as it is.

## Rebuilding

    ./build.sh                                     # a minute; needs blender and uv (for pillow and numpy)
    blender -b --python-exit-code 1 -P verify.py
    blender -b -t 5 -P render.py -- out.png hero|top|front|low|side|right|rear|keys|door|under \
        [open[=0..1]] [key=Play,Stop] [handle=0..1] [tape[=0..1]] [grey] [nonormal] [s=1]

Sizes are in `layout.py`, with the atlas (`../atlas.py`); `build_rq2102.py` makes the meshes and bakes the body's
occlusion with the moving parts hidden, `make_textures.py` paints. In the geometry: the case with its bevelled top
edge, the sloping key end and the rising underside, the raised grille plate, the well, the keys' bay open to the front
over a ledge, the left side's panel let in by 2.5 mm, the door with its bevel, the holder's brackets and the arrow on
the pane, the keys as swept profiles, the ribbed wheel, the handle's grip and rails, the feet (the body stands on them,
2.5 mm over the table). In the textures and the normal map: the grille's slats, grooves and holes, the counter, the
badge, the lettering, the keys' symbols, dishes and grooves, the microphone, the seam, the sockets, the door's ribs
and rim, the mechanism on the well's floor, the underside.

The name plate and the grille are metal in the ORM, all of each chart, on faces of their own (`strip`, `grille`).

## Where the sizes come from

- **140 x 52 x 251 mm**: radiomuseum.org's entry "Slim Line RQ-2102 240 volt, 50 Hz version" (W x H x D). Its other
  RQ-2102 entry says 140 x 53 x 260, which is the length over the handle: in a near-orthographic top photo the handle's
  grip stands 9-10 mm out of a 251 mm body. No manual with a size was reachable (manualslib answers 403).
- **The top's layout** (corner radius 10, grille with 27 slats 4.1 mm apart, the speaker's field 70 mm across and 15 mm
  left of the middle, counter, badge, door, rim, pane, name plate, lettering, keys, microphone): read off iFixit's top
  photo, made straight by the body's four corners and scaled by 140 x 251, with the layout drawn over it.
- **Heights and the left side** (the seam at 31, the underside rising over the last 27.5 mm to 21 at the front, the top
  falling from the door's front edge to 40.5 at the keys' end, the handle at 22.5-28.5, the panel with the sockets and
  the wheel, the feet's places): a true side photo at radiomuseum, with the model's outline drawn over it.
- **The door's hinge and angle**: one photo with the door open (hinge at the rear, the front edge up); 35° is by eye.
- **The handle's travel**: the same photo has it pulled out: 33 mm on the picture at the front's scale, seen at
  roughly 35° from above, so 55 mm. Good to 10 mm at best; the render from that view (`open open handle=1`) agrees
  no better than that, as the photo's camera is not solved.
- **The well, the brackets and the cassette's place**: made to fit the cassette, with its hubs in the middle of the
  pane as in the photos.

## Differences from the real one, and guesses

- The rear end has no straight photo; the teardown photos that show it from the side show nothing on it. It is plain.
- The keys' side profile is from two oblique photos, not a true side view; how far a pressed key goes is a guess
  (no photo has one down), bounded by the ledge. The real ones latch.
- RECORD's box: grey with a white outline and white letters, as the rectified top photo has it; no photo shows a
  colour in it.
- The door is 2.5 mm thick; its rise over the deck and the grille's (1.5) are by eye from a low photo. The holder is
  four plain brackets; the real one is a clear frame with clips, seen only from the front in one photo. The clear
  pane is the middle 68 x 48 mm; the ribbed fields beside it are opaque here.
- The wheel is 48 mm across so that 20 mm of it shows; the real one's diameter is unknown, and it sits in a deeper bay
  of its own. The wheel's travel is guessed.
- The keys are black with grey symbols, as on the radiomuseum units; the iFixit unit's are blue-grey.
- The underside's layout is after the photo; its small lettering is bars, and the battery door does not open.

## References

Photos, not included:

- radiomuseum.org: `panasonic_cassette_recorder_rq_2102.html` and `panasonic_slim_line_rq_2102_240_volt_50_hz_version.html`
  (22 photos: top, both sides, underside, door open, low angle, the type plate, a page of the instructions with the
  parts named).
- iFixit, "Panasonic RQ-2102" and its five guides (41747, 41751, 41754, 41755, 41756): top photos, the underside, the
  battery bay, the handle's frame, the inside.

`renders/photo_comparison.jpg` has photo beside render for the top, the front three-quarter, the side, the low angle
and the door open with the handle out; `renders/` also has a key pressed, the underside, the rear, and the `grey` and `nonormal` views.
