# Suncom TAC-2 joystick for realtime VR

The cream white one with orange buttons, without its cable.

- `tac2.glb`: PNG textures, as `pack_objects.py` reads them.
- `tac2.blend`: source scene, textures in `textures/`.

| | |
|---|---|
| Triangles | 6,716 (4,868 vertices), four meshes |
| Materials | one |
| Textures | 2048 base color, 2048 normal, 1024 occlusion-roughness-metallic |
| Units | metres, real size: 109 x 109 x 116 mm |

The origin is on the table under the stick, which stands 3.5 mm behind the
base's middle. The buttons and where the cable would leave are at -Z, the
lettering reads from +Z.

## Moving it

`Stick` has its origin on its pivot, 34 mm over the table. Turn it by 14
degrees to lean it: about -X to push it away (up), about -Z to the right, and
about the axis between them for the diagonals (`tilt_axis` in `layout.py`,
there in Blender's axes). Its black boot is part of a ball about the pivot, so
it fills the dome's hole however the stick leans.

`Button_Left` and `Button_Right` go straight down by 1.8 mm.

Clips, each from rest to the end and back in 0.2 s: `Stick_Up`, `Stick_UpRight`,
`Stick_Right`, `Stick_DownRight`, `Stick_Down`, `Stick_DownLeft`, `Stick_Left`,
`Stick_UpLeft`, `Fire_Left` and `Fire_Right`.

## Differences from the real one

- No cable, and no hole where it goes in.
- The underside is guessed: no photo showed it. Four feet and three screws.
- The lettering is redrawn, not traced: the striped TAC-2 is squarer than the
  real one.
- The scale is from the ball, taken to be 35 mm. A museum's catalogue gives
  about 4 3/4 x 4 x 4 inches, which fits the height but makes the base 7 mm
  smaller.
- minimarc mirrors no picture of the room, only its light, so the plate and the shaft have little in them;
  the shaft has its bands painted on.

## Rebuilding

    ./build.sh
    blender -b --python-exit-code 1 -P verify.py
    blender -b -t 5 -P render.py -- out.png hero [way=UpLeft] [fire] [s=0.5]

Dimensions are in `layout.py`, colors and lettering in `make_textures.py`.

## References

Measured from photos, which are not included. `photo_cameras.json` holds the
two cameras that were solved, with the plate, the buttons and the ball's height.

- `W`, the white one: [Archyx on Wikimedia Commons](https://commons.wikimedia.org/wiki/File:Suncom_TAC-2_-_white.jpg)
- `O`, a black one: oldmachinery.blogspot.com, August 2017
- Others looked at: [Phaser](https://commons.wikimedia.org/wiki/File:TAC-2.jpg) and
  [Hohum](https://commons.wikimedia.org/wiki/File:TAC-2_vit.jpg) on Wikimedia Commons, and Commodore's pictures of
  its 2026 reissue at playday.one
