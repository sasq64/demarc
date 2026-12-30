# Commodore 1541 for realtime VR

The first 1541 with the rainbow badge, a black bezel and the lever that turns (the Newtronics drive), not the
earlier one with a flap. In minimarc: `pack_objects.py` packs it with `Led_Drive` dark, and its `zone` in `objects.py`
has the two places of a disk, the latch's turn and a box around the lever.

- `1541.glb`: PNG textures, as `pack_objects.py` reads them.
- `1541.blend`: source scene, textures in `textures/`.

| | |
|---|---|
| Triangles | 2,798 (2,724 vertices), four meshes |
| Materials | the drive, and one for each light: same textures, with an emissive factor |
| Textures | 4096 base color, 2048 normal, 2048 occlusion-roughness-metallic |
| Units | metres, real size: 200 x 374 x 97 mm, 402 with the lever and the fuse |

The origin is on the table under the middle of the case. The front is at -Y in Blender and +Z in glTF.
All nodes are children of `C1541`, and none is scaled.

## Nodes

- **`Drive`**: the case, the bezel with its slot, and what stands out of the back.
- **`Latch`**: the lever, with its origin on its pivot. At rest it is open, the arm pointing to the right. Shut is
  a quarter turn about Blender's +Y, which in glTF is the quaternion (0, 0, -0.7071, 0.7071): the arm then
  points down across the slot. The clip `Latch_Shut` does that in 0.25 s.
- **`Led_Power`** (green, left of the bezel) and **`Led_Drive`** (red, in the bezel): material `1541_Led_Power`
  and `1541_Led_Drive`. In the file both are lit; their base colour is the unlit lens, so a light is put out by
  taking its glow away. `pack_objects.py` writes the glow into those nodes' vertices.
- **`Disk_Slot`** and **`Disk`**: empties, for where a disk is. Give `media/floppy525.glb`'s root the place and
  the turn of one of them and it is at the slot's mouth, its first edge 2 mm inside, or all the way in, its last
  edge 8 mm inside the bezel. Both are turned half round about the vertical, so that the label comes last and
  faces up. From one to the other is 139.35 mm straight back.

| glTF, metres | place | turn |
|---|---|---|
| `Latch` | (-0.0304, 0.0559, 0.187) | none |
| `Disk_Slot` | (0.00325, 0.0424, 0.255175) | (0, 1, 0, 0) |
| `Disk` | (0.00325, 0.0424, 0.115825) | (0, 1, 0, 0) |

The slot is a real opening, 144.5 x 3.6 mm and 16 mm deep, and the case's front is open behind the bezel, so a
disk that slides in goes out of sight by itself. The lever has to be open for it: `verify.py` checks that the
shut one is over the slot, and that the disk fits the slot and stays inside the case. `pack_objects.py` keeps
nodes with a mesh only, so the empties' places are not in a pack: take them from the table or from `layout.py`
(`DISK_X`, `DISK_Y`, `DISK_Z`).

## Differences from the real one

- The vents, the seam between the shells, the badge, the sockets and the mains inlet are painted, with normals.
  Only the bezel's recesses, the slot, the lever, the switch, the inlet's block, the fuse and the feet are shaped.
- The bezel's pockets have upright walls and flat floors; the real one's finger recess slopes.
- The lever has no spring or cam, and nothing moves inside the slot.
- The underside is drawn after one photo, and the labels' small print and the serial number are made up
  (220 V, where the photos show American ones).
- No cables.

## Rebuilding

    ./build.sh
    blender -b --python-exit-code 1 -P verify.py
    blender -b -t 5 -P render.py -- out.png hero [shut] [busy] [off] [disk=0..1] [flat] [s=0.5]

Dimensions are in `layout.py`, colors and lettering in `make_textures.py`. Each side of the case is one
rectangle of the atlas, painted as it is seen, in mm.

## References

Measured from photos on Wikimedia Commons, which are not included. The front and the back are from the two
that were taken from the table, made straight with four corners each; the overall size is the known one.
`renders/*_comparison.jpg` has four of them beside the renders.

- `Commodore 1541 front cropped.jpg` and `Commodore64 fdd1541 back.jpg`: front and back, from the table
- `Commodore-64-1541-Floppy-Drive-01.jpg` and `-02.jpg` (Evan-Amos): from above, front and back. That one has a
  brown bezel.
- `1541 CIMG0088.jpg`: the underside
