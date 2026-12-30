# Commodore 64 for realtime VR

- `c64-ktx2.glb`: for Quest. Textures stay compressed on the GPU. The engine
  must support `KHR_texture_basisu`.
- `c64.glb`: the same model with PNG textures, for everything else.
- `c64.blend`: source scene, with a `KeyPress_Demo` ripple over the keyboard.

| | |
|---|---|
| Triangles | 24,384 (66 keys: 20,120, case: 4,264) |
| Meshes / materials | 68 / 2 opaque, with the same textures |
| Textures | 4096 base color, 2048 normal, 2048 occlusion-roughness-metallic |
| GPU memory, with mipmaps | about 32 MB as KTX2, about 128 MB as PNG |
| Units | metres, real size: 406 mm wide |

## Nodes

    C64
    ├── C64_Body
    ├── LED_Power       lit in the file, by its own material's emissive factor
    └── Keyboard        tilted to match the top of the case
        ├── Key_A ...   66 keys, unrotated and unscaled

To press a key, lower its local Y (glTF, Y up) by up to 0.004 from its rest
value. In Blender that is local Z. SHIFT LOCK can latch at about 0.002.

Names: `Key_A`-`Key_Z`, `Key_0`-`Key_9`, `Key_F1` `F3` `F5` `F7`, and `Key_` +
`LEFTARROW PLUS MINUS POUND CLR_HOME INST_DEL CTRL AT ASTERISK UPARROW RESTORE
RUN_STOP SHIFT_LOCK COLON SEMICOLON EQUALS RETURN COMMODORE LSHIFT COMMA PERIOD
SLASH RSHIFT CRSR_UD CRSR_LR SPACE`.

## Rebuilding

    ./build.sh                      # c64.blend and c64.glb
    ./pack_ktx2.py path/to/ktx      # c64-ktx2.glb, needs Khronos KTX-Software
    blender -b --python-exit-code 1 -P verify.py
    blender -b -P render.py -- out.png user [eevee] [press]

Dimensions are in `layout.py`, colors and legends in `make_textures.py`.

## Web viewer

`web/index.html` needs a server: `python3 -m http.server -d web`. After a model
change, run `./pack_web.py` and update the byte counts in `FILES`.

## References

Measured from Wikimedia Commons photos; `photo_cameras.json` holds the solved
cameras. `renders/photo_comparison.png` shows Evan-Amos' public domain photos
next to the model. Key legends use `demarc-logo/C64Keyboard-Regular.otf`.
