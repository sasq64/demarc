# Atari 1050 for realtime VR

The 5.25" drive of the XL line, with the brown front and the Tandon mechanism whose lever turns, to stand beside
`atari800xl`. In minimarc: `pack_objects.py` packs it with `Led_Drive` dark, and
its `zone` in `objects.py` has the two places of a disk, the latch's turn and a box around the lever.

- `atari1050.glb`: PNG textures, as `pack_objects.py` reads them.
- `atari1050.blend`: source scene, textures in `textures/`.

| | |
|---|---|
| Triangles | 2,202 (3,690 vertices), four meshes |
| Materials | the drive, and one for each light: same textures, with an emissive factor |
| Textures | 4096 base color, 2048 normal, 2048 occlusion-roughness-metallic |
| Units | metres, real size: 188 x 304.8 x 88.9 mm (the owner's guide: 7.40 x 12.00 x 3.50 inches, 6 pounds), 311.8 with the lever, which stands 7 mm before the front |

The origin is on the table under the middle of the case. The front is at -Y in Blender and +Z in glTF.
All nodes are children of `A1050`, and none is scaled.

## Nodes

- **`Drive`**: the two shells with the slots cut along the top's edges and down the back, the brown front panel
  with the drive's black bezel sunk into it, the slot, the aluminium band, the pod with the power switch, the
  recess for the sockets, the feet.
- **`Latch`**: the lever, with its origin on its pivot. At rest it is open, lying level over the slot with the
  arm pointing to the right. Shut is a quarter turn about Blender's +Y, which in glTF is the quaternion
  (0, 0, -0.7071, 0.7071): the arm then points down across the slot ("turn the latch on the front of the drive
  to the down (vertical) position", the owner's guide). The clip `Latch_Shut` does that in 0.25 s.
- **`Led_Power`** (red, in the pod under the panel, right of the switch) and **`Led_Drive`** (red, the busy light,
  low on the left of the bezel): material `1050_Led_Power` and `1050_Led_Drive`. In the file both are lit; their
  base colour is the unlit lens, so a light is put out by taking its glow away. The real drive has these two and
  no other.
- **`Disk_Slot`** and **`Disk`**: empties, for where a disk is. Give `media/floppy525.glb`'s root the place and
  the turn of one of them and it is at the slot's mouth, its first edge 2 mm behind the bezel, or all the way in,
  its last edge 8 mm inside the panel's face. Both are turned half round about the vertical, so that the label
  comes last and faces up. From one to the other is 135.35 mm straight back.

| glTF, metres | place | turn |
|---|---|---|
| `Latch` | (-0.038, 0.0688, 0.1524) | none; shut (0, 0, -0.7071, 0.7071) |
| `Led_Power` | (-0.037, 0.0115, 0.1519) | none |
| `Led_Drive` | (-0.057, 0.0392, 0.1484) | none |
| `Disk_Slot` | (0, 0.0566, 0.213075) | (0, 1, 0, 0) |
| `Disk` | (0, 0.0566, 0.077725) | (0, 1, 0, 0) |

The slot is a real opening, 136 x 3.6 mm and 22 mm deep with a dark end that a disk goes through, so one that
slides in goes out of sight by itself. The lever has to be open for it. `verify.py` checks that the shut lever
is over the slot, that neither pose nor the way between them goes through the bezel's lip, the pod or the busy
light, and that the disk fits the slot and stays inside the case. `pack_objects.py` keeps nodes with a mesh
only, so the empties' places are not in a pack: take them from the table or from `layout.py` (`DISK_X`,
`DISK_Y`, `DISK_Z`).

## Colours

Sampled from the studio photos and set against `atari800xl/textures`: the photos' cream is between (209, 202, 189)
and (249, 246, 229) with the light, paler and less pink than the 800XL's (205, 191, 175). The case here is
(214, 207, 188), the brown (52, 41, 33) against the 800XL's (47, 40, 34), the band (198, 199, 197) as metal, and
the bezel and the lever near black, (21, 22, 23) at roughness 0.46 and (38, 38, 39) at 0.36, so that the lever reads as a part of its own: the lever looks light grey in one photo only,
where it mirrors the flash.

## Differences from the real one

- The slots along the top's edges and down the back are cut, 32 a side (counted on one photo as 31 to 33) and
  21 at the back, with flat dark floors: one does not see into the case. The small ones under the back and those
  in the bottom's edges are painted.
- The finger recess is a dish 18.4 x 23 mm and 3.3 deep, cut by the groove, at x = 19: its outline is measured on
  the front photo, its depth is a guess. The groove is the real one's section: the slot at its top edge and a lip
  that slopes up to it from 2 mm below, 3.5 mm deep (the depth is a guess). Their faces and the bezel's lip have
  flat colour, without the grain.
- The bezel's grain, the lettering, the sockets, the DIP switches' window, the power jack and
  the seam of the shells are painted, with normals. The bezel's lip, the slot's groove, the slot, the pod, the
  switch's knob, the recess of the back and the feet are shaped.
- The lever is a bar 10 mm high that stands 6 mm out of the bezel, with a pyramid on its pivot and a ridge 5 mm
  higher along its upper half, ribbed in the normals. The heights are read from one photo from above the front;
  none shows it from the side. The real ridge is grained rather than ribbed.
- Under the front the brown ends straight at the panel's depth, 22 mm, as in the photo of the underside.
- The front panel stands upright and its edges are cut at 45 degrees; the real one's corners are a little rounder,
  and the case's upright corners at the back are cut too.
- On the sides the brown ends along a slanted line, from the band's front edge at the top to 10 mm behind the face
  at the bottom: measured on one photo from the front right, not seen from the side.
- The underside is after one photo: the four feet, the slots in its cut edges (26 a side, counted as 24 to 26,
  painted), six of the screws' holes and the label in its frame. The label's text is that of `1050 label.JPG`, and
  its Atari logo is only the word. The tabs and screws under the front panel are left out.
- The "ATARI 1050" on the band is set in Liberation Sans Bold and URW Gothic Book, which are near the real
  letters but not the same.
- No cables, and nothing moves inside the slot.

## Rebuilding

    ./build.sh
    blender -b --python-exit-code 1 -P verify.py
    blender -b -t 5 -P render.py -- out.png hero [shut] [busy] [off] [disk=0..1] [flat] [grey] [s=0.5] [n=48]

`make_textures.py` needs Pillow and numpy, which `build.sh` takes with `uv run`. Dimensions are in `layout.py`,
colors and lettering in `make_textures.py`. Each side of the case is one rectangle of the atlas, painted as it is
seen, in mm. Views: `hero`, `right`, `front`, `low`, `above`, `rear`, `back`, `top`, `under`, `side`. Without
`busy` the busy light is dark, and `off` puts both out.

## References

The size and the latch's turn are from the *Atari 1050 Disk Drive Owner's Guide* (1982) and the specifications of
the owner's manual, both on archive.org (`Atari_1050_Disk_Drive_Owners_Guide_1982_Atari`, `atari1050ownersmanual`);
the guide's cover and its page on inserting a diskette show the lever shut. The rest is measured from photos on
Wikimedia Commons (category "Atari 1050"), which are not included. The front and the back are from the two taken
straight on, scaled by the bezel's 146 mm and the case's 188 mm; a disk lying on the drive gives the top's scale.
`renders/*_comparison.jpg` has seven of them beside the renders, the front's and the back's with the layout drawn
over the photo, and `band_comparison.jpg` the band's print beside the photo made straight.

- `1050 front pannel.JPG`, `1050 top.JPG`, `1050 side.JPG`, `1050 back.JPG`, `1050 label.JPG` (Mitmap, CC BY-SA 3.0):
  the front with both lights lit, and a drive with a disk on it
- `Atari 1050-7928.jpg`, `-7929.jpg`, `-7931.jpg` (Raimond Spekking, CC BY-SA 4.0): from above the front, from the
  front right, and the back straight on
- `Atari 1050 Diskettenlaufwerk.jpg` (MOS6502, CC BY-SA 3.0): from the front left
- `Atari 1050 disk drive.jpg` (Bilby, CC BY 3.0): the lower front, the lever and the lights unlit
- `TCMI Atari1050 front.jpg` and `rear.jpg` (Daniel Schwen, CC BY-SA 4.0): three-quarter views
- a photo of the underside from a Reddit post, "Atari 1050 dual density disk drive" (r/ unknown), not included
