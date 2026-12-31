# Magazine holder

The plastic magazine file of offices and bookcases: a tall solid end with a finger hole near its bottom, which is
what shows when it stands on a shelf, two side walls that are full height at that end and are cut down on a slant to
a low end, and an open top. The sides and the low end are a lattice: rows of upright slots between level bands, solid
at the edges. One colour of plastic all over, chosen at runtime. `magholder.glb` (PNG textures) and
`magholder.blend`, built by script.

| | |
|---|---|
| Size | 75 wide, 245 deep, 310 high; the low end 126 high; walls and floor 2 mm |
| Capacity | `CAPACITY` 13 magazines: A4 (210 x 297), 5 mm thick, 5.4 mm apart, upright |
| Triangles | `Shell` 3,248, `Shell_Far` 36, `Standin` 130 (`K` = 10 a magazine), `Label` 2 |
| Textures | base colour 1024, normal 512, occlusion-roughness-metallic 512; the label's placeholder 256 x 768 |

Metres, real size. In Blender X is to the right, Y to the back and Z up; the origin is on the table under the
middle of the 75 x 245 footprint. The tall end, with the label and the finger hole, is -Y, which is +Z in the
`.glb`; the low end is +Y. On a shelf the tall end looks out.

In minimarc it is `packs/magholder.pack`: `player/vr/shelf.rs` has the slots' places, as the empties are not packed, and
`player/vr/xr/library.rs` the rest.

## Nodes

All are children of the root `MagHolder`, at the origin, none turned or scaled. Material `magholder` but for the label.

- **`Shell`**: the holder for when it is near, on the desk or in the hand. Its 221 slots (103 in each side, 15 in
  the low end) and the finger hole are real holes, lined; the walls are two sheets 2 mm apart, so it is right from
  inside and outside with back faces culled.
- **`Shell_Far`**: the same outline in 36 triangles with the slots and the finger hole painted dark, for many of them
  in a bookcase a couple of metres away. **Draw `Shell` or `Shell_Far`, never both**: they are in the same place.
- **`Label`**: a paper label on the tall end, 50 x 150 mm, upright, 0.1 mm over the plastic, from 110 to 260 mm
  over the table (the finger hole's middle is at 42 mm, 22 mm across). Material `magholder_label`; its UVs fill 0..1
  over the label, u to the reader's right and v up, so any picture of 1:3 fits. The picture in the file is a
  placeholder. It serves both shells.
- **`Standin`**: 13 magazines as boxes without a bottom. See below.
- **`Slot_First`**, **`Slot_Last`**: empties, where the first and the last magazine go.

**Colour**: both shells are a neutral grey (sRGB 0.8, as `Shell` of `models/media`) with their occlusion in the
base colour and the occlusion map, so the colour wanted is `tint * base`. The painted slots of `Shell_Far` are
nearly black and stay so under any tint. The stand-in keeps its own colours. `pack_objects.py`
marks both shells as tinted (`TINTED`).

## The magazines: two ways

minimarc has the real ones turned around since: the spine to the tall end and the front to +X. `Standin` is as below.

A magazine is taken to be as the models of `models/media`: X across the cover from the spine (at -X), Y up the
page, Z through it from the back cover to the front, the origin in the middle of the back cover; 210 x 297 x 5 mm.
In the holder it stands on its short edge with the spine to the low end, where it shows over the low wall, and the
front cover looking to -X. Magazine 0 has its back at the right wall (+X), so a holder that is not full has
its magazines on that side.

**Near, or in use**: draw real magazines at the slots. Magazine `i` of 0..12 has its root at

    Slot_First + (Slot_Last - Slot_First) * i / 12

with the same turn for all.

| in the `.glb`'s axes, m | translation | rotation (x, y, z, w) |
|---|---|---|
| `Slot_First` (magazine 0) | 0.035, 0.1508, -0.0135 | 0.5, -0.5, 0.5, 0.5 |
| `Slot_Last` (magazine 12) | -0.0298, 0.1508, -0.0135 | 0.5, -0.5, 0.5, 0.5 |

`layout.py` has the same as `slot(i)` and `MAG_X`, `MAG_Y`, `MAG_Z` in mm and Blender's axes, which `verify.py`
holds the file to. `pack_objects.py` keeps only nodes with a mesh, so the empties are lost there.

**On the shelf**: draw `Standin` and no magazines. It has `CAPACITY` boxes of `K` = 10 triangles each (front
cover, spine, top, fore-edge, back cover), each where the real magazine `i` is, and in the index buffer in the
magazines' order from magazine 0: the first `10 * n` triangles are a holder with `n` magazines, and none is an
empty one. Each has a spine of its own in the atlas; the tops and fore-edges are page white; the covers are four
coarse pictures, which show through the slots on the outermost two and on the last of a holder that is not full.
The covers in between are never seen and are there to keep `K` the same for all.

## Rebuilding

    ./build.sh
    blender -b --python-exit-code 1 -P verify.py
    blender -b -t 5 -P render.py -- out.png hero|low|end|side|top|far [color=red,blue] [empty] [n=13] [lod=far] [flat] [grey]

`build.sh` needs `uv` for the textures (pillow and numpy). Sizes, the lattice (`panel`) and the atlas are in
`layout.py`; `build_magholder.py` makes the meshes, `make_textures.py` paints, the far shell's slots from the same
`panel` as the near one's holes. Nothing is baked: the occlusion inside the holder (darker towards the floor and
into the corners) and on the magazines is painted. The normal map has only the far shell's slots and finger hole.

`render.py` tints the shell as minimarc would and draws one holder for each colour given. `far` is five of them
with `Shell_Far` from 2 m; `lod=far` puts `Shell_Far` in any other view.

`verify.py` checks the nodes, materials, sizes and budgets (`Shell` 4,000 triangles, `Shell_Far` 80), the
stand-in's triangles in the file's index buffer and each magazine inside the holder, the label's place and UVs,
the slot empties, and with rays that every slot and the finger hole is open in `Shell` and shut in `Shell_Far`,
that every bar has an outer and an inner face, and that the far shell's corners lie on the near one. In the base
colour it checks that each painted slot is dark and that the plastic is the grey the tint counts on.

## Differences from the real ones

- The size is not a named product's: 75 x 245 x 310 mm, drawn around A4. No maker's page with measurements could
  be read. The lattice's counts (8 rows, 18 slots a row) are near those of the reference picture, not counted off it.
- All edges are sharp; the real ones have rounded corners, a thicker rim and stiffening ribs.
- The slots' edges meet the bars at T-junctions (a bar is one piece from floor to top), which keeps `Shell` at
  3,248 triangles where a mesh without them would need about 5,000.
- No feet, no mould marks or maker's name, and the floor is solid.
- The label is paper stuck on the plastic; some real ones have a clear pocket for a card.
- The far shell's slots are black paint, so nothing of the magazines shows through them from the side.

## References

Not included.

- `kab-1701569058-me.png`, in the repo's root: a shop's picture of four holders of this kind, red, black, white
  and blue. The model is made after it: the upright slots in rows, the slanted sides, the lattice low end, the
  finger hole.
- Shop pictures of the HAN "Klassik" 1601 holder (jh-profishop.de, han-fachshop.de, an Amazon listing), found by
  image search: another lattice (slanted slots, a solid low end) but the same form, and they show the tall end
  straight on, the inside, and several in a row as on a shelf. Used for the proportions of the ends, the short
  level part of the sides' top and the finger hole's place.
- Wikimedia Commons had no plastic holder that could be found before its search refused (`Stehsammler01.jpg`, of
  cardboard, was the one hit).
