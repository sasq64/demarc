# Commodore 1702 for realtime VR

The 13" colour monitor sold for the Commodore 64, built by JVC: the common US
model (NTSC, 120 V, "MADE IN JAPAN" by Victor Company of Japan).

- `1702.glb`: PNG textures.
- `1702.blend`: source scene, textures in `textures/`.

| | |
|---|---|
| Triangles | 4,990 |
| Nodes | `Commodore_1702` with `Monitor`, `Screen` and `Glass`, as the 1084 |
| Materials | the monitor, its LED (emissive), and untextured ones for screen and glass |
| Textures | 4096 base color, 2048 normal, 2048 occlusion-roughness-metallic |
| Units | metres, real size: 380 x 362 x 388 mm |

The origin is the middle of the picture, 272 x 204 mm, 203 mm above the table.
The picture's corners have a radius of 12 mm. `Glass` is a flat pane 4 mm in front
of `Screen`. minimarc leaves both out and draws its own picture and glass there.
The picture plane is 26 mm behind the front of the bezel. The dark surround steps
in twice on the way (`STEPS` in `layout.py`): a flat band 16 mm wide, a wall
13.5 mm deep, a second band 10 mm wide, and a lip at 21 mm around an opening of
284 x 207 mm, which the picture nearly fills.

Below the bezel nothing is hidden: the bezel's lower edge (64 mm up) overhangs by
10 mm, and from there the logo strip slopes forward and down at 29 degrees from upright,
facing the viewer's eyes, to a lip at 42 mm that is level with the bezel's front. The
logo plate with the rainbow and the LED is upright, parallel to the bezel's front and
1 mm behind it (`LOGO_Y`), on a boss that stands 9 mm out of the slope at its top and
is level with it at its bottom. The `MODEL 1702` plate lies on the slope, and the power
button stands out of it (`APEX`, `LIP` and `strip_y` in `layout.py`). The rainbow is
five bars 2.1 mm high with 0.8 mm of plate between them. Under the lip the door is set
back 9.5 mm, and the panel with the two sockets beside it 2.5 mm. The bezel is
foremost, then the lip, the socket panel, and the door.

## Which 1702

- The 1701 has the same case; its plate reads `MODEL 1701` and its rear sockets
  are arranged otherwise. Photos of it were left out.
- The European 1702 (PAL, 240 V) differs on the rear label only: `240V~ 50Hz`,
  `WARNING HIGH VOLTAGE INSIDE` and no FCC text. This one has the US label.
- The 1802 is another monitor altogether (a darker, flatter front).

## Differences from the real one

- No published dimensions were found. The width comes from two replacement
  doors on Thingiverse (307 mm for the door, which is 0.81 of the front) and
  from the tube's screen (Hitachi 370KNB22, about 281 x 211 mm visible); height
  and depth from photos, see `photo_cameras.json`. Depth is the least certain,
  about +-10 mm.
- The real bezel is a few mm wider at its top than at its bottom; here it has
  one width.
- The tube's glass bulges and its edges bow; the picture here is flat, at the
  depth of the glass's edge.
- The front is upright, and so is the real one as far as the photos tell:
  `LEAN` in `render.py` is 0.
- That the logo plate is upright is from close-ups from the left, where its boss shows
  a side wall that is widest at the top; a side photo cannot show it. The `MODEL` plate is
  2 mm thick and parallel to the slope, which the photos do not settle. The button's
  shape is a guess from one side photo. The frame's end piece left of the door, with
  the hinge's pocket, is left out.
- The wordmark is Noto Sans Bold stretched to the real one's length and x-height
  (47.6 and 3.3 mm); the real letters are squarer and heavier.
- The door is shut and one piece with the case. Vents, ribs, the slots in the
  handles' recesses and the door's outline are painted, with normals.
- The rear cover's steps below the neck and its handle opening on top are
  simplified; the recess around the socket plate is left out.
- The lettering is set in Liberation Sans and Noto Sans, not the original
  faces. The serial number and date are made up.
- No mains cable, only its grommet.

## Rebuilding

    ./build.sh                      # 1702.blend and 1702.glb, needs uv for pillow and numpy
    blender -b --python-exit-code 1 -P verify.py
    blender -b -P render.py -- out.png user [on picture.png] [clay] [s=0.5]

Dimensions are in `layout.py`, colors and lettering in `make_textures.py`.

## References

Measured from photos found through image search (c-64.nl, eBay listings,
crtdatabase.com, valoroso.it, invaluable.com) and from archive.org: the user's
manual (`1702-user-manual`), the 1701/1702 service manual
(`1701-1702ServiceManualPreliminary314004-0011984Oct`) and the doors
`thingiverse-3768239` and `thingiverse-3185580`. None of it is included.
The profile below the bezel is from true side photos of two units, with the model's
outline drawn over them (eBay listing pictures `i.ebayimg.com/images/g/uEMAAOSw2l9mMUSF`,
`VEUAAeSwjspqhhHA` and `aooAAeSw-qlqhhHA`, `s-l1600.jpg` each), and from close-ups at
c-64.nl, bidsquare.com, invaluable.com and an Etsy listing of a replacement door.
`photo_cameras.json` holds the solved cameras for a front (`F`), a
three-quarter (`Q`), a side (`S`), a rear (`B`) and a rear three-quarter
(`R`) photo.
