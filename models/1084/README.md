# Commodore 1084 for realtime VR

The European 1084-P, built by Philips. minimarc embeds `../packs/1084.pack`, made of `1084.glb`.

- `1084.glb`: PNG textures.
- `1084-ktx2.glb`: textures stay compressed on the GPU, for engines with
  `KHR_texture_basisu`. minimarc cannot read it.
- `1084.blend`: source scene, textures in `textures/`.

| | |
|---|---|
| Triangles | 6,146 |
| Materials | the monitor, its LED (emissive), and untextured ones for screen and glass |
| Textures | 4096 base color, 2048 normal, 2048 occlusion-roughness-metallic |
| Units | metres, real size: 356 x 318 x 399 mm |

The origin is the middle of the picture, 272 x 204 mm, 174.5 mm above the table.
`Glass` is a flat pane 4 mm in front of `Screen`. minimarc leaves both out and
draws its own picture and glass there.

## Differences from the real one

- The front is upright. The real one leans back about 4 degrees; `render.py`
  adds that for its photo views.
- The slots are painted, with normals, not holes.
- No mains cable, and the serial number is made up.

## Rebuilding

    ./build.sh                      # 1084.blend and 1084.glb
    ./pack_ktx2.py path/to/ktx      # 1084-ktx2.glb, needs Khronos KTX-Software
    blender -b --python-exit-code 1 -P verify.py
    blender -b -P render.py -- out.png user [on picture.png] [s=0.5]

Dimensions are in `layout.py`, colors and lettering in `make_textures.py`.

## References

Measured from photos on crtdatabase.com, bigbookofamigahardware.com and
c64-wiki.com, which are not included. `photo_cameras.json` holds the solved
cameras, for the views `S0`, `S1`, `F` and `B`.
