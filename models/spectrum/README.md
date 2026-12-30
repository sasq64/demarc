# Sinclair ZX Spectrum 48K for realtime VR

The rubber-keyed machine of 1982.

- `spectrum.glb`: the model, with PNG textures.
- `spectrum.blend`: source scene, with a `KeyPress_Demo` ripple over the keyboard.

| | |
|---|---|
| Triangles | 14,502 (40 keys: 7,200, case: 7,302) |
| Meshes / materials | 41 / 1 opaque (`Spectrum`) |
| Textures | 4096 base color, 2048 normal, 2048 occlusion-roughness-metallic |
| Units | metres, real size: 233 x 144 x 30 mm, the 30 from the table with the feet |

The origin is on the table under the middle of the front edge, as the C64's.

## Nodes

    Spectrum
    ├── Spectrum_Body   shell, base tray, faceplate, moulded logo, sockets, feet
    └── Keyboard        on the faceplate at its front edge, tilted 4.5 degrees about X with it
        ├── Key_A ...   40 keys, unrotated and unscaled in the Keyboard's frame

To press a key, lower its local Y (glTF, Y up) by up to 0.0025 (`TRAVEL` in
`layout.py`) from its rest value. In Blender that is local Z. The axis is the
Keyboard's, so a key moves square to the sloping faceplate. A pressed key
still stands 1.5 mm above the faceplate (keys are 4 mm high).

Names: `Key_0`-`Key_9`, `Key_A`-`Key_Z`, `Key_ENTER`, `Key_CAPS_SHIFT`,
`Key_SYMBOL_SHIFT`, `Key_SPACE`.

There is no LED: the 48K has none. The faceplate is painted metal and is not
metallic in the texture; only the MIC, EAR and TV sockets and the power pin are.

## Rebuilding

    ./build.sh                      # spectrum.blend and spectrum.glb, about 3 minutes
    blender -b --python-exit-code 1 -P verify.py
    blender -b -t 5 -P render.py -- out.png top [press] [all] [eevee] [grey] [nonormal] [s=0.75]

Views: `top three bertram rear ports under close corner side low logo tq tq_left`.
`side` is orthographic, from the left; `three` and `low` have the cameras of the
photos they are compared with.

The case is a wedge. The upper shell, the faceplate and the keys are laid out
flat in the faceplate's frame and tilted as one, 4.5 degrees: the case's top is
13 mm above the table at the front edge, the faceplate 22.4 mm at its rear
edge, and the raised part, 4.2 mm above the faceplate, reaches the 30 mm at the
rear. The shell overhangs the base tray, which is set in 1.8 mm, has a groove
under the shell's edge and rounds under to the feet. The split between them
rises from 4.2 mm at the front to 11.5 mm at the rear, so the shell's walls
grow from 9 to 18 mm and the base is a wedge as well. The rear sockets and the
edge connector's slot are openings in the base, up to the shell's edge, with
the labels on the shell above them.

Sizes and every legend are in `layout.py`, colours and the drawing of the
legends and the rainbow in `make_textures.py`. The faceplate is a sheet of
its own, 1 mm proud of the case's lip, with the keys' holes cut through it
and into the case; its wall reaches down to the case, the lower part painted
as the gap. The moulded "sinclair" is geometry, 0.4 mm high, built from a grid over
its blocks without booleans. The
rear labels and all of the underside but the feet are in the textures.

## References

Measured from Wikimedia Commons photos, with the known 233 x 144 mm as the
scale. `renders/photo_comparison.png` shows Nico Kaiser's photos, and two crops of
the three-quarter one, (CC BY 2.0,
"Sinclair ZX Spectrum 48k", Flickr 7160141482, 7160143184, 7160144604 and
7160146440) next to the model. Also used: `ZXSpectrum48k.jpg` by Bill Bertram
(CC BY-SA 2.5) and a close-up of the keys by ccwoodcock (CC BY 2.0, Flickr
6955762772).

The side profile is measured from three low-angle photos, with the keys as the
ruler: "Fuller Box attached to Sinclair Spectrum front view.jpg" by
ButtonPresser1066 (CC BY-SA 4.0), which is the last row of the comparison
sheet, "Sinclair ZX Spectrum (7091646959).jpg" by ccwoodcock (CC BY 2.0) and
Nico Kaiser's three-quarter photo; "ZX Spectrum (shallow angle) (RetroMadrid
2018).jpg" by AUIC Oficial (Public Domain Mark) was looked at for the lip.

Legends use TeX Gyre Heros from `../a1200/fonts` (GUST Font License). The
"sinclair" lettering is drawn from rectangles in `make_textures.py`.

Guessed, as no photo shows them squarely: the keys' 4 mm and the sockets'
heights, the lean of the raised part's ends, how far its slanted
face flares forward at the ends, and how deep the sockets and the circuit
board sit. The profile's heights are good to about a millimetre and the tilt to
half a degree; no photo is a true side view. The serial number is made up.
