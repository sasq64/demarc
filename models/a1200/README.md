# Amiga 1200 for realtime VR

- `a1200-ktx2.glb`: for Quest. Textures stay compressed on the GPU. The engine
  must support `KHR_texture_basisu`.
- `a1200.glb`: the same model with PNG textures, for everything else.
- `a1200.blend`: source scene, with a `KeyPress_Demo` ripple over the keyboard.

| | |
|---|---|
| Triangles | 25,108 (96 keys: 19,010, case and LEDs: 6,098) |
| Meshes / materials | 102 / 5 opaque, sharing one set of textures |
| Textures | 4096 base color, 2048 normal, 2048 occlusion-roughness-metallic |
| GPU memory, with mipmaps | about 32 MB as KTX2, about 128 MB as PNG |
| Units | metres, real size: 492 mm wide with the eject button, 72 mm high |

## Nodes

    A1200
    ├── A1200_Body
    ├── Button_Eject        the drive's
    └── Keyboard            tilted to match the top of the case
        ├── Key_A ...       96 keys, unrotated and unscaled
        │   └── LED_CapsLock    under Key_CAPS_LOCK, moves with it
        ├── LED_Power
        ├── LED_Floppy
        └── LED_HardDisk

### Keys

To press a key, lower its local Y (glTF, Y up) by up to 0.004 from its rest
value. In Blender that is local Z.

Names: `Key_A`-`Key_Z`, `Key_0`-`Key_9`, `Key_F1`-`Key_F10`, `Key_KP_0`-`Key_KP_9`,
and `Key_` + `ESC BACKQUOTE MINUS EQUALS BACKSLASH BACKSPACE TAB LBRACKET RBRACKET
RETURN CTRL CAPS_LOCK SEMICOLON QUOTE INTL_HASH LSHIFT INTL_LEFT COMMA PERIOD
SLASH RSHIFT LALT LAMIGA SPACE RAMIGA RALT DEL HELP UP DOWN LEFT RIGHT KP_LPAREN
KP_RPAREN KP_DIVIDE KP_MULTIPLY KP_MINUS KP_PLUS KP_ENTER KP_PERIOD`.

### LEDs

Each LED is a mesh with a material of the same name. Set the material's emissive
factor to its `extras.emissive_on` for on, and to 0 for off. Only the power LED is
lit in the files.

In Blender, use the custom properties `LED_Power`, `LED_Floppy`, `LED_HardDisk` and
`LED_CapsLock` of the object `A1200`.

## Rebuilding

    ./build.sh                      # a1200.blend and a1200.glb
    ./pack_ktx2.py path/to/ktx      # a1200-ktx2.glb, needs Khronos KTX-Software
    blender -b --python-exit-code 1 -P verify.py
    blender -b -P render.py -- out.png user [eevee] [press] [leds|off] [dark]

Dimensions are in `layout.py`, colors and legends in `make_textures.py`.

## References

Measured from photos of several machines; `photo_cameras.json` holds the solved
cameras. `renders/photo_comparison.png` shows MOS6502's public domain photo
(Wikimedia Commons, `Amiga_1200_Nahaufnahme.jpg`) next to the model. That machine is
German, the model is a UK one.

Not taken from a photo: the caps lock LED's color when lit, and the serial number
and barcode on the label.

## Fonts

Legends use TeX Gyre Heros, a free Helvetica, and the Amiga keys TeX Gyre Termes
(GUST Font License). "A1200" on the badge is EB Garamond (OFL). The licenses are in
`fonts/`. The engraved AMIGA is traced by hand.
