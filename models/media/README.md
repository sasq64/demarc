# Storage media for realtime VR

Four base models, each to be drawn many times with its own colour and label: a compact cassette, a 5.25" floppy,
a 3.5" floppy and a Commodore 64 cartridge. Each has its own `.glb` (PNG textures) and `.blend`.

| | Size, mm | Triangles | Nodes |
|---|---|---|---|
| `cassette.glb` | 100.4 x 63.8 x 12.0 | 1,414 | `Shell`, `Fixed`, `Window`, `Label`, `Label_B` |
| `floppy525.glb` | 133.35 x 133.35 x 1.6 | 530 | `Fixed`, `Label` |
| `floppy35.glb` | 90 x 94 x 3.3 (3.6 at the shutter) | 128 | `Shell`, `Fixed`, `Label` |
| `cartridge.glb` | 68.5 x 89 x 20 | 142 | `Shell`, `Fixed`, `Label` |

Metres, real size. A model lies on its back: in Blender X across, Y up the label and Z through it, the origin in
the middle of the back; in glTF that is Y through it and -Z up the label. The nodes are children of a root
(`Cassette`, `Floppy525`, `Floppy35`, `Cartridge`), all at the origin and never scaled.

Not in minimarc yet: nothing here is in `pack_objects.py` or `objects.py`.

## Nodes, and what is to be done with them at runtime

- **`Shell`** is the plastic that takes a colour. Its base colour is a neutral grey (sRGB 0.8), so the colour
  wanted is `tint * base`. The 5.25" floppy has none: its jacket is always black and is in `Fixed`.
  For a clear cassette, draw `Shell` blended: all of the inside is modelled, not only what shows in the window.
- **`Fixed`** keeps its colours: hubs, tape, rollers, screws, the metal shutter and hub, the disk, the cartridge's
  board. Same material and textures as `Shell` (material `<model>`: 1024 base colour, normal and
  occlusion-roughness-metallic).
- **`Label`** (and `Label_B`, the cassette's other side) is a flat sheet 0.05 mm over the plastic, with a material
  of its own, `<model>_label`. Its UVs fill 0..1 over the label's box, u to the reader's right and v up, so any
  picture of the right shape fits. The texture in the file is a 512 placeholder.
- **`Window`** is the cassette's two clear panes, material `glass`, blended, no texture.

| Label | Width x height, mm | |
|---|---|---|
| cassette | 89 x 39 | a hole of 58 x 17 around the hubs: 15.5 mm from the left, 9.8 from the bottom |
| 5.25" floppy | 101.6 x 38.1 | upper left of the front |
| 3.5" floppy | 70 x 54 | the fold over the edge is left out |
| cartridge | 54.3 x 13.2 | corners rounded by 2 mm in the mesh |

All small detail is in the normal map, made from a height map in mm (`make_textures.py`): screw recesses, the
cassette's ridges, the floppies' recesses, arrow, seams and welds, the cartridge's ribs and grain. The meshes have
the outlines and the holes only, so the models still read with the normal map off (`render.py ... flat`).

## Rebuilding

    ./build.sh [model ...]
    blender -b --python-exit-code 1 -P verify.py
    blender -b -t 5 -P render.py -- out.png <model> front|back|hero|low [tint=r,g,b] [clear] [flat]
    python3 -B compare.py <photos> <renders>     # renders/<model>_<view>_comparison.jpg

Sizes are in `layout.py`, with each model's pieces and which of their faces are painted; the rest of a piece has
one colour. `build_media.py` makes the meshes, `make_textures.py` paints.

## Differences from the real ones

- The cassette's shell is solid with the reels inside it, not two halves; its head openings are painted on the edge.
- The 3.5" floppy's shutter does not slide, and its hub is flush with the back; the write protect hole is open.
- The cartridge's ribs do not notch its outline, and its back is guessed: no photo showed it. The real one has
  no label on its end, so there is none.
- No lettering anywhere (no maker's marks, no "A" on the cassette).

## References

Photos from Wikimedia Commons, not included. Those laid beside the renders in `renders/*_comparison.jpg`
(photo, render, both):

- Cassette: `Compact Cassette 05.jpg` (Shams948, CC0); also looked at `Compact Cassette I (9786186972).jpg`
  and `Compact Cassette tape.jpg` (Rumlin) for the inside.
- 5.25": `5.25-inch floppy disk.jpg` and `5.25-inch floppy disk back.jpg` (Qurren, CC BY-SA 3.0), flat scans.
- 3.5": `3.5" Floppy Disk (Front).jpg` and `(Back).jpg` (DiscoA340, CC0). That one is an HD disk with a plastic
  shutter; the model is a DD disk with a metal one, as `Floppydisk 90mm (3½-inch).jpg` (Usamasaad).
- Cartridge: `CBM64CartridgeInternationalSoccer.JPG` and `CBM64Cartridges.JPG` (ML5, public domain),
  `Radar Rat Race.jpg` (Bultro). Its scale is taken from the width, 68.5 mm.

The floppies' and the cassette's outer sizes are the standards'; everything else is measured in the photos.
