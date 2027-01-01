# Rec room tables

Four pieces of dark, walnut-stained furniture from around 1980 for the basement rec room: solid, plain and
sturdy, with eased edges. One file, `rectables.glb`, one opaque material `RecTables` with 2048 textures
(base colour, normal, occlusion-roughness-metallic with baked occlusion in R), 3,672 triangles.

| Node | Width x depth x height | Triangles | What |
|---|---|---|---|
| `Game_Table` | 1.10 x 1.50 x 0.74 | 1,012 | a 40 mm top of glued boards along Y, aprons set in 60 mm, four 70 mm legs; 0.624 free under the apron, 0.85 and 1.25 between the legs |
| `Coffee_Table` | 1.20 x 0.60 x 0.42 | 1,056 | a 45 mm top, 70 mm legs, a lower shelf with its surface at 0.13 |
| `End_Table` | 0.50 x 0.50 x 0.50 | 1,056 | as the coffee table, 60 mm legs, shelf at 0.13; a lamp stands on its top |
| `TV_Stand` | 1.40 x 0.50 x 0.55 | 548 | a 35 mm top for the television, two sides, a closed back, shelves with their surfaces at 0.092 (on a set-back plinth) and 0.305, a divider at x 0.200 to 0.222; open to the front |

**How the file is laid out.** Each node's origin is on the floor under the middle of its footprint, its
front at -Y (Blender's axes), and no node is scaled or turned. The four are children of the empty
`RecTables` and stand in a row for looking at, 2 m apart: `Game_Table` at x -3, `Coffee_Table` -1,
`End_Table` 1, `TV_Stand` 3. The room's build gives each node its own place.

The tops are flat at exactly the heights above, out to a 6 mm rounded rim (corners 18 mm, the TV stand's
12 mm). The TV stand's bays are 865 and 443 wide, 193 high below and 210 above the middle shelf.

**The wood**, shared with the room's stair and trims: its mean base colour is sRGB `#4a2c17` (`BASE` in
`layout.py`; the painter scales the grain to that mean before occlusion and wear, the texture's mean is
`#472a16`), satin lacquer with roughness 0.45 (`ROUGH`, 0.47 as the mean of the texture), no metal. The grain runs along
each board, wide boards are glued of staves 105 to 135 mm wide, end grain is darker, and the lacquer is
worn lighter on exposed edges. `make_textures.py` paints it as a solid texture, after the desk's painter.

Sizes, the boards and the rounded edges (`TOP_CORNER`, `TOP_EDGE`, `LEG_CORNER`, `FOOT_EDGE`, `RAIL_EDGE`,
`PANEL_CORNER`) are in `layout.py`; the atlas is packed by `../atlas.py`.

    PY="uv run --no-project --with pillow --with numpy python" ./build.sh    # two minutes
    blender -b --python-exit-code 1 -P verify.py
    blender -b -t 5 -P render.py -- out.png game|coffee|end|tv|tvfront|all|edge|joint|under|shelf [grey] [nonormal]

`verify.py` checks the triangles (2,500 to 5,000), the one material, each node's box, origin and place in
the row, the flat tops, the game table's room for a chair at each side (0.62 high, 0.60 wide), the lower
shelves, and that the TV stand is open in front and shut behind.

References: the mood photos in `recroom/` (`rec1.jpg` for the coffee table and the TV stand, `rec4.jpeg`).
No photo of a particular piece was used: the image search answered with a challenge.
