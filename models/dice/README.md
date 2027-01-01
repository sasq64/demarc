# A set of RPG dice for realtime VR

Six opaque plastic dice of a classic 16 mm set, d4, d6, d8, d10, d12 and d20, each its own colour with the numbers
engraved and filled white. `dice.glb` has the low-poly dice, the numerals in the textures; `dice.blend` has them
as the collection `Low`, and in `High` the same dice with the numerals really cut 0.4 mm into the mesh.

| | |
|---|---|
| Triangles | 1812: d4 292, d6 204, d8 200, d10 340, d12 396, d20 380 |
| Meshes / materials | 6 / 1 opaque, `dice` |
| Textures | 2048 PNG in `textures/`: `dice_basecolor` (sRGB), `dice_normal`, `dice_orm` (occlusion, roughness, metallic 0) |
| Texel size | 18 texels a mm on the faces |
| Units | metres, real size; Blender Z up, glTF Y up |

## Nodes

`D4`, `D6`, `D8`, `D10`, `D12`, `D20`: not scaled, not turned, the resting pose is in the mesh. A node's origin is on
the table (z = 0 in Blender) under the die's centre. In the file they stand in a row along X, 30 mm apart in that
order, the row centred on the origin. `D4_High` .. `D20_High` are only in the blend, the same row 45 mm behind.

## Sizes

In `layout.py`, measured over the rounded body:

| Die | Size | Height at rest | Edge radius |
|---|---|---|---|
| d4 | 18 mm along an edge | 15.1 | 1.0 |
| d6 | 16 mm face to face | 16 | 0.9 |
| d8 | 15 mm face to face (24.8 tip to tip) | 15 | 0.8 |
| d10 | 16 mm across, 21 mm tip to tip | 12.4 | 0.8 |
| d12 | 18 mm face to face | 18 | 0.8 |
| d20 | 20 mm face to face (24.8 tip to tip) | 20 | 0.8 |

Checked against Dice Dragons' "Dice size comparison" (dicedragons.co.uk/blogs/dice-advice/dice-size-comparison), which
measured many sets with callipers, "the d6 and d12 flat and all other dice from their lowest to highest points":
d4 16-27, d6 16-18 (16 the standard), d8 24-30, d10 21-27, d12 18-21, d20 23-29 mm. Ours are at the small end of each,
as a 16 mm set is.

Each die is a sharp solid with a ball rolled over it: flat faces, edges that are part of a cylinder and corners that
are part of a sphere (`layout.mesh`). `Low` has 3 to 6 segments across an edge (`SEGMENTS`), `High` 12. The normals
are the ball's, so the flat faces shade flat.

`props/d4.glb` .. `props/d20.glb` have one die each, for a box of a game in the Local folder's `BookCase`: copy them
there and name them in its `container.toml`'s `contents`.

## Numbering

Opposite faces sum to 7 (d6), 9 (d8), 9 (d10, 0 to 9), 13 (d12) and 21 (d20); 6 and 9 are underlined on the d10, d12
and d20. The dice rest with 6, 8, 0, 12 and 20 up; the d4 with its 4 at the top.

- d4: three numbers a face, each at its corner and upright when that corner is up, so the roll is read at the top.
- d6: 1, 2, 3 anticlockwise round their corner.
- d10: a pentagonal trapezohedron, even numbers round one tip (0, 8, 2, 6, 4) and odd round the other, tops to the tip.
- d12: 1 among 2-6 and 12 among 7-11, clockwise round the 12: 7, 9, 11, 10, 8.
- d20: the usual layout (20 among 2, 8 and 14; 1 among 7, 13 and 19; `D20_NEXT`), clockwise round the 20: 2, 14, 8.

The neighbours on the d10, d12 and d20 are read off the Wikimedia photo below; the d8's are only right in their sums.
Numerals are Liberation Sans Bold from this machine (`FONT`), not copied here.

`layout.die(name).faces` is the one table: each face's numerals with their place, turn and height. `build_dice.py`
cuts `High` with it (text to mesh, one boolean a face) and `make_textures.py` paints the same shapes as a height
field: white where it is cut, its slope in the normal map, a little occlusion in the recess, the paint rougher (0.55)
than the plastic (0.3).

## Changing colours

`COLORS` in `layout.py`, one line a die, sRGB; `WHITE` is the paint. Then rebuild.

## Rebuilding

    uv run --no-project --with pillow --with numpy ./build.sh    # half a minute; the painter needs pillow and numpy
    blender -b --python-exit-code 1 -P verify.py
    blender -b -t 5 -P render.py -- renders/row.png row [grey] [nonormal] [high]

`render.py` has the views `row`, `back`, `rake` (a low light, where the recess must show), `d4` .. `d20` close, and
`sheet_d4` .. `sheet_d20`: a copy of the die for each face, that face up and upright, in `layout.py`'s order, which
is how every number is read. `high` renders the `High` collection of the blend in the same view.

## References

- "Dice (typical role playing game dice).jpg", Wikimedia Commons: the look of the set, the d4's corners, the
  neighbours on the d10, d12 and d20.
- "10-sided dice 250.jpg" and "4-sided dice 250.jpg", Wikimedia Commons.
