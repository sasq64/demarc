# IBM PS/2 Model 55 SX (8555) for realtime VR

`ps2_55sx.glb` (embedded PNG textures) and `ps2_55sx.blend`. Metres, real size, the origin on the table under the
middle of the case. Blender Z up with the front at -Y; exported Y up, so in glTF the front is +Z.

| | |
|---|---|
| Triangles | 4,356 (body 4,304, of them 408 bare metal; switch 30, button 18, two lights 2 each) |
| Materials | 1 opaque (`PS2_55SX`) and the lights' (`LED_Power`, `LED_Disk`: same textures, emissive) |
| Textures | 4096 base colour, 2048 normal, 2048 occlusion-roughness-metallic (baked occlusion in R) |
| Size | 406 x 397 x 102 mm; the switch's lever stands 2.9 mm further out of the front |
| Top | flat and plain at 101 mm: 397 wide x 381 deep. The bezel's top, the first 16 mm, is 1 mm higher |

## Nodes

    PS2_55SX              empty, at the origin
    ├── PS2_55SX_Body     cover, bezel, rear panel, ports, chassis and feet
    ├── Power_Switch      the white lever in the front's right end, origin on its pivot
    ├── Button_Eject      the drive's blue button, origin in the middle of its face
    ├── LED_Power         green, under the blank panel's right end; lit in the file
    ├── LED_Disk          amber, the drive's light left of the slot; off in the file
    ├── Disk_Slot         empty: a disk at the slot's mouth
    └── Disk              empty: a disk all the way in

No node is scaled or turned. Places in glTF axes, metres:

| Node | Origin | Moves |
|---|---|---|
| `Power_Switch` | (0.1712, 0.0760, 0.1915) | on in the file: the lever points out and 22° up. Off: turn it +44° about X (the lever goes down). It stays in its pocket all the way |
| `Button_Eject` | (0.0088, 0.0685, 0.1985) | pressed: 3 mm along -Z |
| `LED_Power` | (0.1245, 0.0584, 0.1926) | 6.0 x 2.8 mm |
| `LED_Disk` | (-0.0566, 0.0689, 0.1978) | 5.5 x 2.6 mm |
| `Disk_Slot` | (-0.02075, 0.07625, 0.2375) | |
| `Disk` | (-0.02075, 0.07625, 0.1435) | |

The lights are quads with their own materials, named as the nodes, which share the body's three textures.
`LED_Power` has its `emissiveFactor` set, `LED_Disk` has none; both carry `extras.emissive_on`, the colour when lit
(power 0.2, 1.0, 0.1; disk 1.0, 0.55, 0.05).

## The drive

`media/floppy35.glb` goes at `Disk_Slot` as it is, without a turn: its shutter end (+Y in Blender, -Z in glTF)
leads and its label is up. Its origin is the middle of its underside. It slides along -Z to `Disk`.

| | mm, in `layout.py`'s axes (x right, y from the bezel's face to the back, z up) |
|---|---|
| Slot's mouth | x -67.25 .. 25.75 (93 wide), z 75.6 .. 80.2 (4.6 high), black walls, 112 deep |
| Disk at `Disk_Slot` | its underside at z 76.25, its middle 39 in front of the bezel's face: 8 mm of it is in |
| Disk at `Disk` | its middle 55 behind the face: it lies from 8 to 102 mm in, out of sight behind the thumb hollow (4.8 deep) |
| Travel | 94 mm |
| Button's hole | x 3.3 .. 14.3, z 65.3 .. 71.7 (11 x 6.4), 12 deep |
| Button | 10.5 x 5.9, 8 long, its face level with the bezel's frame (0.8 mm proud of the drive's panel); travel 3 mm |

`verify.py` moves a 90 x 94 x 3.3 box from `Disk_Slot` to `Disk` in 40 steps and asserts that it touches no face.

## Size: what the published numbers include

406 x 397 x 102 mm is IBM's figure (ardent-tool.com/qtechinfo/GJAN-43VMV7.html).

- **397 includes the plastic bezel.** A side photo (an eBay listing, see below) shows the steel cover ending
  flush with the rear and the bezel standing 16 mm in front of it: with the whole side taken as 397 the cover is
  381 mm, which is 15.0 in. The rear panel is 5 mm inside the cover's end.
- **102 includes the feet.** The camera fitted to the Commons rear photo with the model's corners puts the rear
  panel's lower edge 6 mm and the cover's top 101 mm over the floor; the front photos give a bezel face of
  about 90 mm with a recessed chassis and a gap under it. So the chassis is from 5 mm, the bezel from 12 mm, the cover's top
  is at 101 and the bezel's at 102. The feet's height (5 mm) is the gap in the photos, not measured.
- Scale check: the drive's panel is 107.5 mm wide and its slot 93 (a 3.5" bezel is 101.6, a slot about 91).

## Rebuilding

    uv run -q --no-project --with pillow --with numpy ./build.sh [workdir]    # a minute
    blender -b -t 5 --python-exit-code 1 -P verify.py
    blender -b -t 5 -P render.py -- out.png hero|front|drive|low|rear|back|ports|top|under|left|right
        [off] [busy] [switch=off] [pressed] [disk=0..1] [flat] [grey] [s=1] [cam=... res=WxH]
    blender -b -t 5 -P render_setup.py -- out.png three|front|side    # with ../1084 on top and ../modelm in front

`renders/setup.png` and `setup_side.png` are that last one, to check scale: the 1084's feet stand on the flat top.

Sizes are in `layout.py`. `build_ps2_55sx.py` makes the meshes (`geo`, with the occlusion bake) and exports
(`final`); `make_textures.py` paints. The bezel's face and the rear panel are built of cells, each as deep as the
last box of `layout.py` over it, so a recess is moved by changing its numbers. Painted steel is not metal in the
ORM; the bare plate with the ports, the D connectors' shells and the mini-DIN rims are metal and have vertices of
their own (a second mesh joined without merging).

In the normal map and base colour only: the vents in the front and in the left side, the badge, the seams, the
slot covers and their screws, the connectors' pins, the fan's blades, the moulded logo and the labels.

`photo_cameras.json` has the cameras fitted to the three Commons photos (`render.py`'s `cam=` and `res=`), from
six corners each. `renders/overlay_*.jpg` are the model's edges over those photos, `renders/photo_comparison.png`
the photos, the overlays and the model from the same cameras.

## Photo sources

- Wikimedia Commons, `Category:IBM_PS/2_Model_55_SX`:
  - `IBM_PS2_model_55SX.jpg`, Tobias Blersch (Abitos), CC BY-SA 3.0 / GFDL: from above the front.
  - `Ibm_8555-401_front.jpg`, `Ibm_8555-401_back.jpg`, `Ibm_8555-401_386sx.jpg`, okqubit.net, public domain:
    front and rear of an 8555-041, and its board.
- For checking only, not in `renders/`: eBay listing photos of 8555-031/041/061 found through Bing image search
  (`i.ebayimg.com`): a square view of the left side, a front from above and three rears.

## Differences from the real one / what was guessed

- The row under the panels is a flat recess 6 mm deep. On the real one it may slope; no photo showed it from the side.
- The side photo shows something standing out in front of the bezel low at its near end that I could not name; left out.
- Which light is which is a guess: the rectangle under the blank panel's tab is taken as the power light (green)
  and the dot on the tab as the fixed disk's (painted, never lit). `LED_Disk` is the floppy drive's own light;
  its colour (amber) is a guess, all photos show it off.
- The switch is a plain lever with a round end; its on angle (22° up) is a guess, every photo shows it off (down).
- The panels' corners are square (about 1.5 mm radius on the real one). The bezel's corners (4 mm) and its front edge
  (2.5 mm), the cover's bends (3 mm), the fan's guard, the feet and the connectors are round in the mesh.
- The Commons unit (8555-041) and the Commons three-quarter one differ in the drive's face and the vents; the model
  follows the 041. The eject button has no print.
- The rear panel is grey plastic with a bare plate only round the ports, as the photos show; the slot covers are
  painted dark there, so they are not metal. Three blank covers are painted; the labels' text is lines, not words.
- The right side is plain (seen only at a slant in the front photo); the left has the vents and the cover lock from
  the side photo. The underside is plain, with four feet whose places are guessed.
- The cover is 1.5 mm narrower than the bezel on each side and 1 mm lower; estimated from the photos, not measured.
- Colours are from the clean Commons three-quarter photo; the 041 in the other two has yellowed.
