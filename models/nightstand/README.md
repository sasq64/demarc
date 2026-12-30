# Nightstand

A 1980s lacquered three-drawer nightstand (sold as a "Berryman" nightstand), for the VR room.
590 wide, 440 deep, 600 high, the plinth included. The handles are not counted in the depth:
they stand 25 mm out of the 440 (the owner's size fits the carcass; with them it is 465).

Built from nine photos of one Instagram post, https://www.instagram.com/p/CwkGx54P1TF/
(a pair of them, from three quarters, from above, with the drawers out, and close-ups of a
handle, the reeded band and the lower front corner). The photos are not in the repo.

## Nodes

Metres, Blender Z up, exported Y up. Nothing is scaled.

| Node | What | Origin (Blender, m) |
|---|---|---|
| `Nightstand` | top, body, plinth, back and the five inside faces of the opening | on the floor under the middle of the 590 x 440 footprint; the front is at -Y |
| `Drawer_1` | top drawer: front, reeded band under it, handle, box, the maker's label inside its left side | (0, -0.214, 0.4815) |
| `Drawer_2` | middle drawer, with a band | (0, -0.214, 0.3085) |
| `Drawer_3` | bottom drawer, no band | (0, -0.214, 0.1525) |

A drawer's origin is the middle of its front face (band included). It slides along -Y
(Blender; +Z in the `.glb`), by at most `TRAVEL` in `layout.py`: **0.270 m**. Out by that,
110 mm of its box is still in the carcass. In photo 5 the drawers are out by about 155,
215 and 265 mm, top to bottom.

## Sizes (`layout.py`, mm)

- Top slab 24 thick, its upper edge rounded with 16, standing 2 out over the body all round.
- Vertical corners, all four: radius 30. The upright strip beside the drawers is 6 flat plus the corner, 36 in a front view.
- Base 68 high with the reveal: 1 behind the body, its upper edge rounded with 5, then a dark reveal 3 high and 6 deep
  under the body, whose lower edge is rounded with 3.
- Opening 518 wide, from 80.5 to 570. Drawer fronts 514 wide and 18 thick, 4 behind the strips' plane, 2 from the
  opening at the sides and the top, edges rounded with 4: 568-427, 392-257, 222-83. Under the first two a band of
  four half-round beads, 8 apart, 32 high, standing 3.5 out of the front's face, their ends rounded off.
- Handle, a finger pull: a D-shaped flap 47 wide, 32.5 long and 6 thick, flat edge up, hanging outwards at 40 degrees
  from a neck 30 x 10 x 10; hollow behind. It reaches 31 out of the front's face (25 out of the 440) and 27 down;
  the neck's top is 15 below the front's top.
- Drawer box 484 x 380, walls 12, lower than the front by 22.
- Lacquer: roughness 0.15 on carcass and fronts (0.11 to 0.21 with smudges, scuffs up to 0.29), 0.2 inside the drawers.

One material, `Nightstand`: 1024 base colour, normal and occlusion-roughness-metallic. The
beads and handles are geometry (they are seen from the side at close range, where a normal
map shows no outline); the texture has the colours, the label and faint wear. Occlusion is
baked twice: with the drawers shut for the outside, and with each node alone for the boxes,
the fronts' edges and the inside of the carcass, so that a drawer pulled out is not black.

## Build

    ./build.sh                                        # a minute; needs uv for pillow and numpy
    blender -b --python-exit-code 1 -P verify.py
    blender -b -t 5 -P render.py -- renders/front.png front
    blender -b -t 5 -P render.py -- renders/open.png open [grey] [nonormal] [pull=270,0,0]

Views: `front side back three_quarter top open handle corner low`, and `p1`..`p9`, cameras
after the nine photos (`photo_cams.json` has the five that were solved from the corners).
