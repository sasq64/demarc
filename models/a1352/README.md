# Amiga 1352 "tank" mouse for realtime VR

The Commodore-labelled one, made in Malaysia, without its cable.

- `a1352.glb`: PNG textures; what `../packs/mouse.pack` is made of.
- `a1352-ktx2.glb`: textures stay compressed on the GPU, for engines with
  `KHR_texture_basisu`. minimarc cannot read it.
- `a1352.blend`: source scene, textures in `textures/`.

| | |
|---|---|
| Triangles | 5,758 (4,798 vertices), three meshes |
| Materials | one |
| Textures | 2048 base color, 2048 normal, 1024 occlusion-roughness-metallic |
| Units | metres, real size: 70 x 111 x 32 mm |

The origin is on the table under the middle of the mouse; the cable end points
to -Z.

## Clicking

`Button_Left` and `Button_Right` have their origins at their hinges. Turn one
about its own X by -1.6 degrees to press it; the front edge goes down 1.2 mm.
The clips `Click_Left` and `Click_Right` do that and let go again, in 0.13 s.

## Differences from the real one

- The strain relief belongs to the cable, so it is left out too. Its hole is
  closed a little way in.
- The ball does not turn.
- The serial number is made up.

## Rebuilding

    ./build.sh                      # a1352.blend and a1352.glb
    ./pack_ktx2.py path/to/ktx      # a1352-ktx2.glb, needs Khronos KTX-Software
    blender -b --python-exit-code 1 -P verify.py
    blender -b -P render.py -- out.png user [press] [s=0.5]

Dimensions are in `layout.py`, colors and lettering in `make_textures.py`.

## References

Measured from photos, which are not included: the scale is from two taken on a
cutting mat with a 1 cm grid. `photo_cameras.json` holds the solved cameras.

- `A` and the underside, both on the mat: lyonsden.net
- `T1`, `T3`, `T5`, `T6`: refurbished-commodore.com
- `M`: ami64.com
- `W`: [moparx on Wikimedia Commons](https://commons.wikimedia.org/wiki/File:Commodore_Amiga_Mouse.jpg)
