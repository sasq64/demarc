# Amiga 1010 for realtime VR

Commodore's external 3.5" drive of the Amiga 1000, the beige box with the check mark, after the pattern of the
`1541` and the `atari1050`.

- `a1010.glb`: PNG textures, as `pack_objects.py` reads them.
- `a1010.blend`: source scene, textures in `textures/`.

| | |
|---|---|
| Triangles | 2,674: `Drive` 2,554, `Button_Eject` 110, `Led_Drive` 10 |
| Materials | `A1010`, and `A1010_Led_Drive` for the light: same textures, with an emissive factor |
| Textures | 4096 base colour, 2048 normal, 2048 occlusion-roughness-metallic |
| Units | metres, real size: 155.4 x 203.2 x 69.85 mm (Commodore's sheet: 2.75" x 6.12" x 8", H x W x D, 2 lbs) |

The whole is 155.4 x 231.7 x 69.85: the button stands 3.5 mm before the face, and the cable's grommet and a stub of
the cable 25 mm behind the back. The origin is on the table under the middle of the case (the 203.2). The front is
at -Y in Blender and +Z in glTF. All nodes are children of `A1010`; none is scaled or turned.

## Nodes

- **`Drive`**: the bezel, the two shells, the feet, the grommet with 22 mm of cable.
- **`Button_Eject`**: its origin is the middle of its face. Pressed is 2.5 mm straight in (glTF -Z); it then still
  stands 1 mm out of the bezel.
- **`Led_Drive`**: the one light, a red window 6 x 2 mm at the right end of the groove under the button. Material
  `A1010_Led_Drive`, lit in the file; its base colour is the unlit lens. The real drive has no power light.
- **`Disk_Slot`** and **`Disk`**: empties. `media/floppy35.glb`'s root at one of them, without a turn, is at the
  slot's mouth with 8 mm of it in, or all the way in. From one to the other is 101.5 mm along glTF -Z.

| glTF, metres | place |
|---|---|
| `Button_Eject` | (0.03905, 0.03335, 0.1051), 16.5 x 6 mm at its foot |
| `Led_Drive` | (0.0598, 0.01935, 0.1005) |
| `Disk_Slot` | (0, 0.04515, 0.1406) |
| `Disk` | (0, 0.04515, 0.0391) |

| | mm, in `layout.py`'s axes (x right, y from the bezel's face to the back, z up) |
|---|---|
| Slot | x -46.5 .. 46.5 (93 wide), z 44.6 .. 49.0 (4.4 high), dark walls from 9.5 behind the face to 116 |
| Band the slot is in | x -48.25 .. 48.25, 2.5 deep, its lower lip sloping up to the face at z 42.35 |
| Thumb channel | x -23.25 .. 23.25, from z 61.85 down to the groove at 18.35, 4 deep, sides and top sloping |
| Finger pocket | x -12.75 .. 12.75, z 34.85 .. 54.85, 7.5 deep; the opening is 8.25 high there |
| Disk at `Disk_Slot` | underside at z 45.15, from y -86 to 8 |
| Disk at `Disk` | from y 15.5 to 109.5: 8 mm behind the pocket's floor; its edge still shows in the slot from straight in front |
| Button's hole | x 30.3 .. 47.8, z 29.85 .. 36.85, 8 deep |

`verify.py` moves a 90 x 94 x 3.3 box from `Disk_Slot` to `Disk` in 40 steps and asserts that it touches no face.
The shells are open behind the bezel for it. `pack_objects.py` keeps nodes with a mesh only: take the empties'
places from the table.

## Size: what the published numbers include

The sheet's width is the case's: the 23-pin socket's screws (44.3 mm apart, a DB-25's 47.04 less one pitch) give
156.6 mm on the straight rear photo. With that width the same photo has the case 69.3 high from its lower edge, so
the 2.75" is taken with the feet, which are 1 mm. A photo of the underside gives 203 to 206 deep with the bezel,
so the 8" is the case without the cable. The slot's opening measures 94 mm in the front photo made straight (a
disk is 90); the model's is 93.

## Colours

Sampled against the photos' backgrounds: (174, 169, 161) on (203, 206, 214), (170, 165, 156) on (183, 187, 191),
(212, 204, 190) on white. The case is (211, 204, 188), a little warmer and yellower than the `a1200`'s
(209, 205, 196); the button is (219, 211, 188), a shade yellower than the case as in most photos.

## Differences from the real one

- Depths of the front are read from photos from above, not measured: channel 4 mm, slot's band 2.5, pocket 7.5,
  groove 1.5, the button 3.5 proud, the bezel 16 deep with a 1 mm gap behind it.
- The channel's sloping walls are 2.5 mm wide; the real right one looks wider than the left in the brochure photo.
- The vents over the back's upper edge are cut, 14 of them, with flat dark floors: one does not see into the case.
  How far they reach over the top (8 mm) is from oblique photos.
- Painted, with normals: the badge, the grain, the 23-pin socket in its opening, the screws' holes, the 11 slots
  and the label of the underside, the seam's shadow. The label's text is that of a German unit's, without its
  "Funkentstört" line, CSA mark and small print's exact wording.
- The cable is a straight stub that ends 25 mm behind the back.
- The feet are 1 mm high plain pads; their height is a guess.
- Nothing moves inside the slot, and a disk does not drop when it is in: its last edge is seen through the slot.

## Rebuilding

    ./build.sh [workdir]
    blender -b --python-exit-code 1 -P verify.py
    blender -b -t 5 -P render.py -- out.png hero [off] [pressed] [disk=0..1] [media=floppy35.glb] [nonormal] [grey] [s=0.5] [n=48]

`make_textures.py` needs Pillow and numpy, which `build.sh` takes with `uv run`. Dimensions are in `layout.py`,
colours and lettering in `make_textures.py`. The bezel's face is a grid of cells, each with a depth, and walls
where neighbours differ (`cell` in `build_a1010.py`). Views: `hero`, `right`, `front`, `close`, `low`, `above`,
`rear`, `back`, `top`, `under`, `side`, `sidelow`, or `cam=x,y,z,tx,ty,tz,lens`. `disk` needs `../media/floppy35.glb`
built, or `media=` with another copy.

## References

Photos are not included. `renders/*_comparison.jpg` has them beside the renders; the front's and the rear's have
`layout.py` drawn over the photo made straight.

- Size and weight: "Amiga 1010 Specifications", Commodore's sheet, archive.org `amiga-1010-specs-01`; its cover
  photo shows the front's relief best. The user's manual (`amigaexternaldrive1010`) has no sizes.
- Front, made straight by the bezel's corners: historybit.it, "Floppy Amiga A1010"
- Rear straight on: oldcrap.org, "Amiga 1010 FDD" (`dsc_0026-2.jpeg`)
- Sides: AmiBay, "Another Commodore A1010 Floppy Drive" (attachments 163236, 163237) and "Commodore Amiga A1010
  External Floppy Disk Drive" (268729, 268730)
- Underside: bigbookofamigahardware.com (a unit with a "property of Commodore" label: feet, holes, slots) and
  AmiBay "Amiga 1010 Floppy boxed" (89586) and "Amiga 1010 external floppy for parts" (228196) for the label
- From above: AmiBay "Amiga A1010 3.5 Disk Drive (external)" (203964); low: AmiBay 228195; with a disk: AmiBay 86030
- Three-quarter view, and the bezel alone held in a hand: eBay listings (`i.ebayimg.com/images/g/WBkAAeSw0JdpFOBT`,
  `XS4AAeSwSGdqjK-4`)

None of these is under a free licence as far as known.
