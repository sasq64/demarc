# Window and night street for the VR room

A Swedish two-light casement window of the 1970s with its sill, curtains and
radiator, and the street outside it at night, lit by sodium lamps.

- `window.glb`: the model, PNG textures.
- `window.blend`: source scene.

| | |
|---|---|
| Triangles | 4,975 (inside 4,048, street 927) |
| Meshes / materials | 9 / `window` opaque, `glass` blended, `street` unlit |
| `window` textures | 2048 base color, 2048 normal, 2048 occlusion-roughness-metallic |
| `street` textures | 1024 base color, 512 emissive |
| Units | metres; the opening is 1.00 x 1.20 in a 0.25 wall |

The origin is the middle of the wall opening on the wall's inner face,
`plan.WINDOW` in `../room/plan.py`. In Blender the street is +Y and the room
-Y; in glTF that is -Z and +Z.

## Nodes

    Window
    ├── Window_Frame    reveal, frame, sashes, sill board, handles, roller blind
    ├── Window_Glass    two panes, material glass
    ├── Curtain_Rod
    ├── Curtain_L
    ├── Curtain_R
    ├── Radiator        with valve and pipes down to the floor
    ├── Sill_Cactus     origin under its saucer
    ├── Sill_Car        origin under its middle, turned 28 degrees
    └── Street          everything outside, material street

## Drawing the street

`street` needs no light. Its base color is the finished picture: the light of
the lamps and windows is baked in, and the lanterns and lit windows are in it
too. Draw it unlit. The emissive texture holds only what shines (lanterns, lit
windows, the glow over the horizon), for bloom or a flickering
television; adding it on top is optional.

The street is dark and plain on purpose: from the desk only a slice of it shows. `EXPOSURE` and `SHINE` in
`make_textures.py` say how bright it is, `lit` in `flats` in `build_window.py` which windows are.

`window` is double sided, as the curtains are single sheets.

The lanterns, in the model's frame (Blender axes): the near one at
(-6.6, 6.4, 1.3), seen from the seat through the left pane, and one across the
street at (4.0, 12.0, 1.3), which is the one that shines through the window
onto the left wall over the bed. Both are high pressure sodium, linear RGB
(1.0, 0.42, 0.08). They repeat every 30 m along the street.

## Rebuilding

    ./build.sh                      # window.blend and window.glb, about ten minutes
    ./build.sh "$(mktemp -d)" street    # only the street, with the inside as it was: two minutes
    blender -b --python-exit-code 1 -P verify.py
    blender -b -t 5 -P render.py -- out.png seat|front|down|room|... [day] [bare]

Dimensions are in `layout.py`, the curtain print, the windows across the
street and the sky in `make_textures.py`. `render.py` puts the model in a
stand-in for the room from `plan.py`.

## References

Wikimedia Commons: "Fönsterbröstning, fönsterbänk, radiator" (radiator, valve
and pipes), "Fönsterbänk friliggande" and "Fönsterbänk inbyggd" (sill and
frame), "Gordijnen aan venster" (curtains), "Rew13k04-089 window handle",
"Ikkuna", "Night street lights-other", "Sodium vapor street light at night
along Terrace Boulevard in Ewing, New Jersey". Flickr: "Redhill Winter by
Streetlight", "Typiskt pojkrum", "1980s bedroom at the Finnish Museum of
Games". Geograph: "Street lighting, Mercia Way, Warwick".
`renders/comparison.jpg` shows three of them next to an earlier build.
