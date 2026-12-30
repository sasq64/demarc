# IBM Model M for realtime VR

The IBM Enhanced Keyboard, part 1391401: the 101-key US layout sold with the
PS/2, with the grey oval badge top left and the lock-light label top right.
The legs are folded and it lies on the table.

- `modelm.glb`: the model, with PNG textures.
- `modelm.blend`: source scene; the root's `LED_Num`, `LED_Caps` and
  `LED_Scroll` properties switch the lights.

| | |
|---|---|
| Triangles | 11,582 (101 keys: 8,282, case: 3,294, LEDs: 6) |
| Meshes / materials | 105 / 1 opaque (`ModelM`) and the LEDs' (`LED_Num`, `LED_Caps`, `LED_Scroll`: same textures, emissive) |
| Textures | 4096 base color, 2048 normal, 2048 occlusion-roughness-metallic |
| Units | metres, real size: 487 x 207 x 45 mm, the 45 from the table with the feet; 48.2 over the keys; 245 deep with the plug and the cable's stub |

The origin is on the table under the middle of the front edge. In the `.glb`
X is right, Y up, Z to the user; the rear is at Z = -0.207. Nothing is metal.

## Size

Two sizes are published: 492 x 210 x 58 mm with the legs out (deskthority) and
487 x 207 (sharktastica). On the straight top photo the case is 1.0986 times as
wide as 23 key pitches at the home row, which is 481 mm before allowing for the
key tops being some 10 mm nearer the camera than the case's edge, and 486 to 491
with the camera 1.0 to 0.5 m away. A camera fitted to the key wells put the
492 mm outline 6 to 8 mm outside the photo's on each side and the 487 mm one 2
to 5 mm, so **487 x 207** is built. The photo cannot tell them apart for certain:
the camera's distance is not known.

The height is measured in the case's own frame from one oblique side photo
(Beardsmore's 1391406, legs out; see *Photos*), with a camera fitted to six
points of the top face (rms 5.6 px of 1280, about 2 mm): with the top plane
taken as 19 mm at the front and 46 at the rear, the upper shell's lower edge
comes out 7 to 9 mm up along the whole side, parallel to the top's slope minus
the wedge, so the shell is 12 mm thick at the lip and 38 at the rear. The 19
and 46 themselves are not measured: the photo gives the wedge's shape, not how
far the tray reaches below the shell (5 mm built). The published 58 mm is with
the legs out.

## Nodes

    ModelM
    ├── ModelM_Body    case, badge, lock-light label, plug and cable stub, folded legs, feet
    └── Keyboard       at the origin, not turned
        ├── Key_A ...  101 keys, each at its place on the curved bed and turned about X; none scaled
        ├── LED_Num    green; lit in the file
        ├── LED_Caps   off in the file
        └── LED_Scroll off in the file

The key bed is a section of a cylinder of 580 mm radius (`BED_R`), its axis
along X and over the keyboard: the rows stand on an arc, leaning towards the
user by 4.9 degrees at the bottom row and 16.2 at the function row, all caps of
one shape. A key's node is on the bed, turned about X by the bed's tilt there
(`bed_angle` in `layout.py`).

To press a key, move it along its **own** up axis: local Y in glTF, local Z in
Blender, so `translation -= rotation * (0, travel, 0)`, by up to 0.004
(`TRAVEL` in `layout.py`). A pressed key keeps its skirt in the well, 1.2 mm
above its floor, and `verify.py` checks that no two keys meet with either or
both pressed.

Names: `Key_A`-`Key_Z`, `Key_0`-`Key_9`, `Key_F1`-`Key_F12`,
`Key_KP_0`-`Key_KP_9`, and `Key_` with `ESC PRINT_SCREEN SCROLL_LOCK PAUSE
BACKQUOTE MINUS EQUALS BACKSPACE TAB LBRACKET RBRACKET BACKSLASH CAPS_LOCK
SEMICOLON QUOTE RETURN LSHIFT COMMA PERIOD SLASH RSHIFT LCTRL LALT SPACE RALT
RCTRL INSERT HOME PAGE_UP DELETE END PAGE_DOWN UP LEFT DOWN RIGHT NUM_LOCK
KP_DIVIDE KP_MULTIPLY KP_MINUS KP_PLUS KP_ENTER KP_PERIOD`. `Key_KP_PLUS` and
`Key_KP_ENTER` are two rows high, `Key_KP_0` two keys wide.

The LEDs are as the Atari ST's: a quad each on the label, with a material of
its own name that shares the textures. `LED_Num` has its `emissiveFactor` set,
the other two have none, and all three have what on is in the material's
`extras.emissive_on` (green 0.2, 1, 0.1).

## What is modelled and what is painted

- The case is two parts, as the real one. The upper shell is one swept outline
  (`PROFILE` in `layout.py`): a flat top sloping 7.4 degrees, a round lip, a
  round rear, a flat underside 6.5 mm up. Its ends are rounded (7 mm) and lean
  in by 3 mm. The tray is a box set in under it: 7 mm at the ends, 6 at the
  front, 2 at the rear, so the shell overhangs it all round.
- The sunken panel round the keys follows the bed: 9 mm under the rim at its
  front edge, 10.4 at the lower rows, 3.6 at the function row, 0.5 at the rear.
  A rounded 4 mm ramp leads down to it. Each block of keys has its own well
  with a dark floor 6.2 mm down.
- The plate with the lock lights stands 3 mm over the rim at its rear and is
  flush at its front, so it faces the user more than the rim does.
- Under the tray: two cork feet at the front and two pads at the rear are
  modelled; the folded legs in their recesses, four screw recesses along the
  rear, four slots at the front edge and the label are painted.
- Key tops are flat, and fall 0.12 mm per mm to the rear against the bed, so
  they are nearer level than the bed is: the cylindrical dish and the grain are in the normal map.
  Legends are in the base colour, in Nimbus Sans; `SysRq` and `Break` are on
  the fronts of their caps, in green, each front with a chart of its own
  (20 texels per mm).
- The badge is an oval 0.4 mm proud; the lock label is paint.

## Rebuilding

    ./build.sh            # two minutes; needs blender and uv
    blender -b -t 5 --python-exit-code 1 -P verify.py
    blender -b -t 5 -P render.py -- out.png three     # views: user plan three threer rear under keys keysr side front back low low_rear sysrq; cam=photo_cameras.json:<name> for a photo's camera
                                                      # options: press [all], leds, off, grey, nonormal, eevee, s=<scale>

## Photos

Kept out of the repository. `renders/photo_comparison.png` has the three free
photos with the model's lines drawn over them, each beside a render from the
camera fitted to it (`photo_cameras.json`).

| Photo | Author, licence | Used for |
|---|---|---|
| [IBM Model M 1391406 -- side](https://commons.wikimedia.org/wiki/File:IBM_Model_M_1391406_--_side.jpg), and `side, angled`, `rear`, `bottom`, `cable exit`, `foot, lowered`, `foot, raised` of the same set | Daniel Beardsmore, public domain | side outline, rim, tray, panel depth, how far the caps stand over the rim; rear; underside. A 1996 UK keyboard with a fixed cable: same case |
| [Model M 1391401 keyboard](https://commons.wikimedia.org/wiki/File:Model_M_1391401_keyboard.jpg) | Kaldari, CC0 | top overlay; where the cable leaves |
| [CompuAdd-Model-M-Back](https://commons.wikimedia.org/wiki/File:CompuAdd-Model-M-Back.JPG) | Engicoder, CC0 | underside of a 1993 one with the speaker grille |
| [IBM Model M keyboard](https://www.flickr.com/photos/35034355597@N01/24685579619) | lmorchard, CC BY 2.0 | three-quarter overlay (some caps of that keyboard are swapped or missing) |
| [1989](https://www.flickr.com/photos/25307084@N00/4936056560) and [1993 Model M label](https://www.flickr.com/photos/25307084@N00/4935465999) | Ryan Finnie, CC BY-SA 2.0 | the label under the keyboard |
| [IBM Model M Keyboard (1391401)](https://www.flickr.com/photos/79895788@N05/31840375352), [corner](https://www.flickr.com/photos/79895788@N05/31148285744) | bujcich, CC BY-NC-ND 2.0 | top layout, width, legends, colours; rim, ramp and caps close up |
| [IBM Model M, Unicomp SpaceSaver M side view](https://www.flickr.com/photo.gne?id=7495025304) | Stephen Foskett, all rights reserved | the side: wedge, round rear, legs (out in the photo) |
| [IBM Model M - 04](https://www.flickr.com/photo.gne?id=21179858821), [- 02](https://www.flickr.com/photo.gne?id=21145778276) | Flickr, all rights reserved | lock-light label on the raised rim, keypad, how far the caps stand over the rim |
| [IBM Model M](https://www.flickr.com/photo.gne?id=8268283901) | Michael Wiellett, all rights reserved | the bed's curve from the front |
| [1992 IBM Model M (1391401)](https://www.flickr.com/photos/17957612@N00/3255268475) | mattjb, CC BY-NC-SA 2.0 | which caps are grey; where the cable leaves |

## Differences from the real one / what was guessed

- **Side outline**: measured from one photo, see *Size*; the overlay's outline
  lies on the photo's side within about 2 mm, except the lip, which the model
  has some 3 mm further out. The rim is straight within 2 mm in that photo.
  The height over the table (tray depth, feet) is a guess.
- **Bed radius** 580 mm and the panel's depth: fitted to five depths read off
  the side photo at the left end of the rows (rim over the cap's top less the
  cap's height); 400 to 600 mm fit within 1 mm. The caps' 13 mm over the bed is
  what makes the tops land 9.4 mm over the rim at the function row and 2.6 to
  4.8 at the others, against 10.6 and 2 to 4.5 read from the photo. These
  readings move by 2 to 3 mm with the camera's focal length, which the photo
  fixes poorly.
- The lock-light plate's 3 mm lift is read by eye from the cable-exit photo.
- The underside follows the 1391406's: no speaker grille is modelled, as that
  one has none. Whether a 1987 to 1990 1391401's tray has the grille's slots
  was not settled. The label is made up (ID, date and plant) in the real one's
  layout. Legs are painted folded; ribs and drain channels are left out.
- The cable is a 28 mm stub from a plug in the rear, 106 mm left of the middle
  as on the 1391401 top photo, 20 mm up. The SDL socket's shape and height are
  a guess: no rear photo of a 1391401 was found.
- In the top overlay (8 points picked by hand, lens distortion not modelled,
  rms 5.5 px of 1280) the keys are within about 3 mm.
- Legends are in a Helvetica look-alike, placed by eye against the top photo
  in quadrants; the keypad's second legends are grey as in the photo.
- A key that is two rows high is one flat cap on the curved bed.
