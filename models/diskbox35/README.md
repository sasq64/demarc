# Disk box for 3.5" floppies

The lockable desktop diskette box of the late 1980s and the 1990s, the kind sold under many names: a beige tray
that is low at the front and high at the back, and a smoked clear lid with a flat top and a sloping front that
turns on round pins on the tray's sides, low at the back. A key lock in the lid's slope and a grip under it. One row of 40 disks. `diskbox35.glb` (PNG textures) and
`diskbox35.blend`, built by script.

| | |
|---|---|
| Size | 106 wide (112.4 over the pins), 196 deep (204 with the front ledge and the ears), 112 high, mm |
| Capacity | `CAPACITY` 40 disks, 4 mm apart, leaning back by 12° |
| Triangles | `Base` 568, `Lid` 360 (280 clear, 80 opaque), `Standin` 400: `K` = 10 a disk, `Label` 2 |
| Textures | base colour 2048, normal 1024, occlusion-roughness-metallic 1024 |

Metres, real size. In Blender X is to the right, Y to the back and Z up; the origin is on the table under the
middle of the 106 x 196 box. The front, low and with the lock, is -Y, which is +Z in the `.glb`.

In minimarc it is `packs/diskbox35.pack`: `player/vr/shelf.rs` has the slots' places, as the empties are not packed, and
`player/vr/xr/library.rs` the rest. The clear part of `Lid` is packed as `Lid_Clear`.

## Nodes

All are children of the root `DiskBox35`, none scaled.

- **`Base`**: the tray, with its inner lip, the ledge across the front with the catch's slot, the two pins' heads and the feet.
  Material `diskbox35`.
- **`Lid`**: its origin is on the pins' axis, 30 mm over the table and 94 mm behind the middle (in the `.glb`
  0, 0.03, -0.094), and it is shut at rest. Two primitives: the clear shell with the grip and the two ears that
  reach down outside the tray to the pins, material `diskbox35_lid` (no texture, `BLEND`, double sided, one wall,
  baseColorFactor 0.09 0.06 0.035 with alpha 0.5, as the 5.25" box), and the lock with its cam in `diskbox35`.
- **`Label`**: a paper label on the lid's slope, 80 x 40 mm, 0.1 mm over it, 5 mm above the lock. Its origin is `Lid`'s: give
  it the same turn (`Lid_Open` does not move it). Material `diskbox35_label` with a placeholder picture, one sided; its UVs
  fill 0..1, u to the reader's right.
- **`Standin`**: 40 disks as boxes without a bottom, material `diskbox35`. See below.
- **`Slot_First`**, **`Slot_Last`**: empties, where the first and the last disk go.

**Opening the lid**: turn `Lid` about its own X by -100°; in the `.glb`'s axes the rotation is
`(-0.76604, 0, 0, 0.64279)` (x, y, z, w). The clip `Lid_Open` goes there from shut in half a second.
The lid then stands a bit past upright with its back panel down behind the tray, clear of the table, as the
real one does, and clears the tray and the disks all the way.

## The disks: two ways

**Open, or in use**: draw `models/media/floppy35.glb` at the slots. Disk `i` of 0..39 has its root at

    Slot_First + (Slot_Last - Slot_First) * i / 39

with the same turn for all. Disk 0 is the backmost, so a box that is not full has its disks at the back. They
stand shutter down with the label's end up and the label to the front, leaning back.

| in the `.glb`'s axes, m | translation | rotation (x, y, z, w) |
|---|---|---|
| `Slot_First` (disk 0) | 0, 0.05055, -0.08443 | 0, 0.77715, 0.62932, 0 |
| `Slot_Last` (disk 39) | 0, 0.05055, 0.07157 | 0, 0.77715, 0.62932, 0 |

`layout.py` has the same as `slot(i)` and `DISK_X`, `DISK_Y`, `DISK_Z` in mm and Blender's axes, which
`verify.py` holds the file to. `pack_objects.py` keeps only nodes with a mesh, so the empties are lost there.

**Shut**: draw `Standin` and no floppies. It has `CAPACITY` boxes of `K` = 10 triangles each (front, top, left,
right, back), each where the real disk `i` is, and in the index buffer in the disks' order from disk 0: the first
`10 * n` triangles are a box with `n` disks. They are painted in the atlas in the five plastics of `PLASTICS` in
`player/vr/made.rs` times the shell's grey (`variant(i)` in `layout.py` says which disk has which), with a label and
the shutter on the front, which only shows on the frontmost. Disk `i` of the real ones looks the same when its
plastic is `PLASTICS[variant(i)]`; any others will change colour when the lid opens.

## Rebuilding

    ./build.sh
    blender -b --python-exit-code 1 -P verify.py
    blender -b -t 5 -P render.py -- out.png hero|photo|front|side|rear|top|lock|arm [open] [real|empty] [n=40] [flat] [nolid]
    python3 -B compare.py <photos> renders     # renders/*_comparison.jpg

Sizes and the atlas are in `layout.py`, `build_diskbox35.py` makes the meshes and bakes the tray's occlusion,
`make_textures.py` paints. The normal map has the slots for dividers in the floor and the long walls, the lock's
face and the plastic's grain; the meshes have all outlines, so it reads with the normal map off (`flat`).

`verify.py` checks the nodes, materials and sizes, the stand-in's triangles in the file's index buffer, every
real disk at its slot against the tray and the shut lid, and the lid against tray and disks on its way open.

## Differences from the real ones

- No dividers or index tabs: they would be in the way of evenly spaced disks. Their slots are in the normal map.
- The size is not a named product's. No maker's page or listing with measurements could be read, so the
  box is drawn around the disks (90 x 94 x 3.3 mm, 40 of them) with the proportions of the photos; a seller's
  note of 110 x 130 x 200 mm for a 45-disk box of this kind is the only figure found, and agrees but for the height.
- The ears are flat plates 0.8 mm outside the lid's walls, and the pins are only their heads, outside the ears.
- The tray's back is upright; some of the real ones are cut away under the hinge.
- The lid is one wall without thickness, and its top edge is cut in two steps instead of rounded. Blended at
  alpha 0.5 it is lighter against a bright wall than the darkest of the real ones.
- The lock does not turn and there is no key. Its cam stays in the lid, over the tray's lip.
- No maker's mark. The label is a plain sticker, not taken from a photo.

## References

Photos from Wikimedia Commons, not included:

- `Contenitore floppy RPS.jpg` (Bultro, CC BY-SA 4.0): the same kind of box, by RPS, for 5.25" disks, open;
  the wedge, the lid standing behind, the lock in the lid. Beside the render in `renders/open_comparison.jpg`.
- `Diskette box (1).jpg` to `(6).jpg` (Pavel Ševela / Wikimedia Commons, CC BY-SA 3.0): a Hama box for 3.5"
  disks, two rows; the smoked lid over disks, the lock and the grip. In `renders/closed_comparison.jpg` and
  `renders/lock_comparison.jpg`.
- Also looked at: sellers' photos of boxes of this kind for 5.25" disks (side views shut and open, for the
  lid's slope, the ears and the pins), the DiskBank Media Mate advertisement, BYTE April 1984, as scanned on vintagecomputing.com
  ("The Lowly Disk Box"), and `MF-2HD Disketten 3½-inch floppy disks 3½-inch floppy disk storage.JPG` (Iswoar, CC BY-SA 3.0).

The comparison pictures in `renders/` contain the first two photos, under their licences.

`renders/modes_comparison.jpg` and `renders/modes_arm_comparison.jpg` have the shut box with the stand-in on the
left and with 40 real floppies on the right.
