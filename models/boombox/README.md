# Red double cassette player for realtime VR

A stereo radio recorder of the mid 80s in red plastic: two cassette decks in
the middle under the tuning scale, a round speaker at each end, keys on top, a
handle and an aerial. No real model: the name on it is made up.

- `boombox.glb`: the model with PNG textures.
- `boombox.blend`: source scene.

| | |
|---|---|
| Triangles | 2,136 |
| Meshes / materials | 1 / 1 opaque |
| Textures | 2048 base color, 2048 normal, 2048 occlusion-roughness-metallic |
| Texel size | front, top and doors 0.24 mm |
| Units | metres: 0.48 wide, 0.11 deep, 0.15 high; 0.54 to the aerial's tip |

One node, `Boombox`: its origin is on the table under its middle, the front is
-Y in Blender. Nothing on it moves: the doors, the keys, the handle and the
aerial are part of the one mesh. The aerial leans 34 degrees to -X.

## Rebuilding

    ./build.sh
    blender -b --python-exit-code 1 -P verify.py
    blender -b -t 5 -P render.py -- out.png front|photo|top|back|close

Dimensions and the texture atlas are in `layout.py`. `make_textures.py` draws
each face as it is seen, in mm from its lower left corner; the two speakers
share one drawing, as do the keys.

## References

Two photos at Wikimedia Commons: `Limitgold.jpg` (red Sharp GF-919s, for the
colour, the decks side by side and the round speakers; that one is 0.78 m
wide, too large for the desk) and `Telefunken PCR 77 bass booster 4 band stereo
radio recorder (51879121781).jpg` (for the size and the layout: speakers at the
ends, the decks under the scale, the keys on top).
`renders/photo_comparison.jpg` has both over the model.
