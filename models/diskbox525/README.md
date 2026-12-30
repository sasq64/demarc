# 5.25" disk box for realtime VR

The lockable desk box for 100 5.25" floppies in one row, as sold in the 1980s under many names (the photos
used are of a `DBP-5100BL` and two unnamed ones of the same kind; a Fusion `DS-5100L` and a `JSY-100` are the same
box): a beige tray, low at the front and stepping up to a tall back, and a smoked clear lid whose sides hang down as
round ears over two pins low at the tray's back, with a key lock in its sloping front and a finger grip under it. `diskbox525.glb` (PNG textures), `diskbox525.blend`.

156 x 345 x 143 mm (159 over the hinge pins, 352 with the grip; the tray itself is 153 wide, inside the lid's ears). Metres, real size, never scaled. The origin is on
the table under the middle of the tray; the front, with the lock, is at -Y in Blender and +Z in glTF.

| Node | Triangles | Material | |
|---|---|---|---|
| `Base` | 650 | `diskbox525` | the tray with its feet, hinge pins and the lock's catch |
| `Lid` | 294 + 114 | `diskbox525_lid`, `diskbox525` | two primitives: the clear lid with its ears, grip and stacking pads, and the lock, which is not clear. Origin on the hinge's axis |
| `Standin` | 1,200 | `diskbox525` | 100 disks of 12 triangles, see below |
| `Label` | 2 | `diskbox525_label` | a paper label on the lid's slope, 80 x 40 mm, 0.1 mm over it. Its origin is `Lid`'s: give it the same turn. Its picture is a placeholder, its UVs fill 0..1 |
| `Slot_First`, `Slot_Last` | | | empties: where `media/floppy525.glb` goes |

All are children of the empty `DiskBox525`. `diskbox525` is textured: base colour 2048 (sRGB), normal 1024,
occlusion-roughness-metallic 1024 with the tray's baked occlusion in R. `diskbox525_lid` has no texture:
`alphaMode` BLEND, double sided, `baseColorFactor` (0.09, 0.06, 0.035, 0.5), roughness 0.08; one wall thick, with a
1.2 mm strip along its lower edge for its thickness. Draw it after everything opaque.

## The lid

It turns about the X axis through its origin, (0, 0.046, -0.1605) in glTF: the pins, 46 mm up and 12 mm from the
back. Open is 100 degrees, top to the back, where it stands leaning back a little as in the photos:

    rotation (x, y, z, w) = (-0.76604, 0, 0, 0.64279)

Its back wall starts 16 mm over the pins, which is what lets it swing down behind the tray; below that the tray's
own back shows.

The clip `Lid_Open` goes from shut to that in half a second. `verify.py` checks every 5 degrees of the way (0 to 100) that
the lid cuts neither the tray nor the disks.

## The disks: two ways to draw them

`CAPACITY` = 100 disks, 2.8125 mm apart, leaning back by 15 degrees against the sloping back wall. Disk 0 is the
backmost. They stand on their head-slot edge with the label's edge up and the label facing the front.

**Open, or in use:** draw `media/floppy525.glb` at the slots. Its root gets this place and turn (glTF, metres, in
the box's own axes), the same turn for all, and the places evenly between:

| | translation | rotation (x, y, z, w) |
|---|---|---|
| `Slot_First`, disk 0 | (0, 0.070703, -0.151939) | (0.608761, 0, 0, 0.793353) |
| `Slot_Last`, disk 99 | (0, 0.070703, 0.126500) | (0.608761, 0, 0, 0.793353) |

Disk i is at `Slot_First + (Slot_Last - Slot_First) * i / 99`. The same numbers are `disk_origin(i)` and
`DISK_TURN` in `layout.py` (in mm, Blender's axes, y from the front). The empties are in the `.glb`, but
`pack_objects.py` keeps only nodes with a mesh.

**Shut:** draw `Standin` instead. Each disk is `K` = 12 triangles and 24 vertices of its own, and they are in
the index buffer in disk order, so the first `12 * n` triangles (`36 * n` indices) are a box with n disks. Within a
disk: 2 the lower front, 2 the upper 30 mm of the front, 2 the top edge, 2 the left edge, 2 the right edge, 2 the
back. Each is the box of the real disk, exactly. The fronts are painted in the atlas as the real ones look:
the jacket as `media/make_textures.py` paints it, the disk in the hub's and the head's openings, and a label,
in four colours spread over the row (`variant(i)` in `layout.py`).

Only the frontmost disk's lower front can be seen, so a renderer that minds the overdraw of drawing 100 faces from
the back can leave the first 2 triangles of every other disk out.

## Rebuilding

    ./build.sh
    blender -b --python-exit-code 1 -P verify.py
    blender -b -t 5 -P render.py -- out.png hero|front|low|side|rear|top|inside|lock [open] [n=37] [real] [flat] [nolid]
    python3 -B compare.py <photos> renders

`n` is how many disks are in the box, `real` draws that many `floppy525.glb` at the slots instead of the
stand-in, `flat` leaves the normal map out. Sizes, the slots and the atlas are in `layout.py`;
`build_diskbox525.py` makes the meshes and bakes the occlusion, `make_textures.py` paints.

The floor's ridges and slots, the grooves in the side walls, the mould line and the lock's face are in the
normal map; the meshes have the outlines.

`renders/modes_comparison.jpg` has the stand-in beside the real disks, full and with 37;
`closed_`, `open_` and `filled_comparison.jpg` have photos beside renders.

## Differences from the real one

- No loose dividers or index tabs: they would be in the way of evenly spaced disks. Their slots are in the floor.
- The disks have no paper sleeves, in both ways of drawing them, and stand evenly spaced and all at one angle.
- The sizes are not from a data sheet: none was found. The width follows from the disk (133.35 mm, with
  5.8 mm to spare at each side), the height from a disk leaning by 15 degrees, the length from the photos'
  proportions (about 2.2 times the width) and 100 disks; the wedge's line, the lid's slope and the lock's place
  are read from the photos.
- The hinge's height (46 mm), the ears' radius and the step in the tray's rim are read from oblique photos, not
  measured. The four stacking pads on the lid are flat squares 1.2 mm over it, without sides.
- The lock has no key and does not turn; its cam is a flat bar. The real catch is a moulded tab with a slot.
- The underside is guessed: four feet, nothing else. No maker's mark or model plate.

## References

Not in the repo. Shop listings' photos, found through an image search; all rights are their sellers':

- `a33.jpg`: Etsy listing 1776485225, "Vintage Floppy Disk Storage Box With Keys 5.25 Inch": shut, empty, from
  the front right. The shape of the tray's side, the lid's lip and slope, the lock.
- `b03.jpg`, `b34.jpg`, `h00.jpg`, `h04.jpg`, `h05.jpg`: eBay item 135495233570, "Vintage Complete Floppy Disk /
  Diskette Lock and Key Storage Box": front, both sides, from above, open. The lid's tint, the opening angle,
  the inside.
- `b31.jpg`, `g03.jpg`, `g04.jpg`, `g05.jpg`: Etsy listing 1764171272, "Vintage Plastic Floppy Disk Storage Box
  With Keys", a `DBP-5100BL`: from above, open with its dividers. The proportions of the 100-disk box, the hinge.
- `a08.jpg`: Etsy listing 1609448754, a full lockable box seen from the front (it is for 3.5" disks): the lock
  and how disks show through the lid.
- `diskbank_large.jpg`: Amaray's DiskBank Media Mate advertisement, BYTE April 1984 p. 149, scan from
  vintagecomputing.com ("Retro Scan of the Week: The Lowly Disk Box"): another kind of box, for how disks lean.
