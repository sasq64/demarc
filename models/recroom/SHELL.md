# The rec room's shell

`shell.glb` (PNG textures) and `shell.blend`: a carpeted floor, grooved plywood
panelling, a tile ceiling, and a stair along the south wall with a rail and
three cupboard doors under it. Places come from `plan.py`, other sizes from
`shell_layout.py`.

| | |
|---|---|
| Triangles | 7,701: walls 1,236, floor 790, ceiling 796, trim 708, shaft 478 and its door 134, stair 581, rail 2,284, cupboard doors 196, 232 and 266 |
| Materials | `carpet`, `panel`, `ceiling`, `wood` |
| Textures | `shell_carpet_*` 2048 (2.0 m a repeat), `shell_panel_*` 2048 (2.44 m: two sheets of 1.22), `shell_ceiling_*` 1024 (1.2 m: 2 x 2 tiles), `shell_wood_*` 2048 (an atlas); each base colour, normal and occlusion-roughness-metallic |
| Light grid | walls, floor, ceiling, shaft and steps in 0.3 m cells; `verify_shell.py` allows no edge over 0.62 m in them |

## Nodes

    RecShell
    ├── Floor             carpet
    ├── Walls             panel; the south and east walls end where the stair hides them
    ├── Trim              wood: skirting, and a cove at the ceiling
    ├── Ceiling           open over the stair, east of STAIR_WALL_X
    ├── Shaft             panel, its top ceiling, the door's casing and sill wood
    │   └── Door          a flush pine door on the east wall; origin at its south edge on the floor above
    ├── Stair             steps (carpet), string (wood), the side under it (panel), the cupboard's inside (wood, dark)
    ├── Rail              wood: newel, handrail, twelve turned balusters
    └── Cupboard_Door_1 .. _3    origin on the hinge: the low, west edge, at the door's back and bottom

A cupboard door turns about Z (glTF Y) at its origin, by 0 to 90 degrees to open into the room.
The doors lie on the panelling, 3 mm apart, and lap 15 mm over one opening, 0.38 m deep and closed.
The handrail runs on past the ceiling into the shaft, along its north wall.
Only the cupboards' knobs reach over `STAIR_Y[1]`, by 28 mm.

## Textures

- The two woods of the room: DARK is the desk painter's pine stained to sRGB #4a2c17 (`stain` in
  `shell_textures.py`), LIGHT is that pine as it is (`desk/make_textures.py`, its `Wood`).
- The atlas (`REGIONS` in `shell_layout.py`): a chart for each door, and two strips of 1 mm a pixel with the
  grain along x, which trims, string, rail and balusters repeat along their length.
- Panelling: UVs run round the room in metres / 2.44. Carpet and ceiling: plan metres / their repeat.
- Occlusion is painted (grooves, the doors' sunk panels), not baked.

## Rebuilding

    PY="uv run --no-project --with pillow --with numpy python" ./build_shell.sh    # about a minute
    blender -b --python-exit-code 1 -P verify_shell.py
    blender -b -t 5 -P render_shell.py -- /tmp/shell_ seat,sofa,corner,foot,doors

`shell_textures.py wood` paints one of `carpet,panel,ceiling,wood` alone.

## References

The mood pictures in `recroom/` at the repo's root (`rec1.jpg` for panelling, carpet and stair). No other photos were used.
