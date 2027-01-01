# A 1980s basement rec room for realtime VR

A windowless basement of 7.6 x 5.2 m under a 2.25 m tile ceiling: rust carpet wall to wall, grooved plywood
panelling, a stair along the south wall with cupboards under it, a corduroy sofa before a 26" television between
pine bookcases, a board-game table for four under a stained-glass pendant, and the standard room's desk against
the north wall. In the app it is the settings' Location "Rec room", see below.

- `recroom.glb`: the whole room, PNG textures, with a second UV set for the lightmaps.
- `textures/recroom_light_<name>.png`: the baked light, four grey maps of 2048.
- `recroom.blend`: the same with its lights.
- `plan.py`: where everything is. Room coordinates are Blender's: X east, Y north, Z up, the origin in the middle of
  the floor. `SEAT` is the eyes of someone at the desk, looking north; `SOFA_SEAT` of someone on the sofa, looking west.
- `shell.glb` and `SHELL.md`: floor, walls, ceiling and stair.

| Part | From | Nodes |
|---|---|---|
| Shell | `shell.glb` | `Floor`, `Walls`, `Ceiling`, `Trim`, `Shaft` with `Door`, `Stair`, `Rail`, `Cupboard_Door_1`-`_3`, `Light_Switch` with `Switch_Toggle` |
| Desk, its lamp | `../desk`, `../lamp` | as in the standard room, 10 mm from the wall; `Drawer_1`-`_3` slide |
| Chairs, one at the desk and four at the table | `../recchair` | `Chair` |
| Bookcases, two beside the television and three on the south wall | `../bookcase` | `Bookcase` |
| Dark tables | `../rectables` | `Game_Table`, `Coffee_Table`, `End_Table`, `TV_Stand` |
| Sofa | `../sofa` | `Sofa` |
| Television | `../tv27` | `TV`, `Screen` (not lit), `LED_Power` |
| Games shelf | `../gameshelf` | `GameShelf` |
| Painting with its lamp | `../painting` | `Painting`, `Painting_Glow` |
| Lamps | `../reclamps` | `Pendant`, `Table_Lamp`, `Floor_Lamp`, `Stair_Light`, each with a `*_Glow` |

The copies of a part share its material. The woods are the desk's pine and a walnut stain, sRGB #4a2c17.

## Light

One lightmap of four channels, each a grey map of its own from the bake: what it holds times `LIGHT_MAX` (4.0, as
in `../room`) times its colour in `LIGHT_COLORS` is the light, so colour and strength can change without a bake.
What a wall's colour does to the light it bounces is lost.

| Map | Channel in the pack | What | In the app |
|---|---|---|---|
| `lamp` | red | the desk lamp, the standard room's spot | clicked as there |
| `tv` | green | the television's picture, white | no switch: it has the colour of the picture (`TV_GAIN`) |
| `sofa` | blue | the table lamp on the end table | a click on it; on when one sits down on the sofa |
| `room` | alpha | the pendant, the floor lamp, the stair's globe and the painting's lamp | the switch on the wall by the stair (`Light_Switch`) |

A shade's own faces have the light of `GLOWS` in their map. The light near the floor lamp, the globe and the
painting's lamp is over `LIGHT_MAX` and clips.

## In the app

`pack_recroom.py` writes `recroom.pack` from `recroom.glb`, the maps and `plan.py` (`just vr-recroom`), which
`room.rs` embeds as `Location::RecRoom`. Its head has, besides what the standard room's has:

- `sits` (`SITS`): the sofa and the four chairs at the table, each a box to point at, the eyes and the turn; the
  desk with its chair (`DESK_HIT`) takes one back.
- `tv` (`TV_PICTURE`): where the television's picture is, which shows what the monitor does.
- `doors`: the lower steps of the stair (`STAIR_HIT`), back to the standard room, whose door leads here.
- the desk's three drawers, its top and lamp at the standard room's places from `SEAT`, so what stands there does here.

- `tables` (`TABLES`): the tops of the game table, the coffee table and the end table, which things are put down on.
- a light's `ambient`: what its map has on the desk and on each of those tops, times `AMBIENT`, which is what it
  does to what moves about there. `pack_recroom.py` prints them.

The bookcase by the television is the last of `BLOCKS` and `RESTS`, for the library, which is not there yet.

## Rebuilding

    blender -b -t 24 --python-exit-code 1 -P build_recroom.py -- nobake              # seconds: no lightmaps
    blender -b -t 24 --python-exit-code 1 -P build_recroom.py -- size=1024 samples=24  # 3 minutes: a trial bake
    blender -b -t 40 --python-exit-code 1 -P build_recroom.py                        # 20 minutes: the four maps at 2048, 256 samples
    blender -b -t 16 -P render.py -- <dir> corner,lounge,north realtime              # as an engine draws it
    blender -b -t 16 -P render.py -- <dir> corner,lounge                             # Cycles with the lights

Each part is built in its own directory first (`PY="uv run --no-project --with pillow --with numpy python"
./build_shell.sh` here for the shell). `realtime` takes `room=0` and the like to switch a map off. After a bake, pack:

    uv run --no-project --with astc-encoder-py --with numpy --with pillow python pack_recroom.py

`the_rec_room_from_its_seats` and `the_rec_room_has_seats_a_switch_and_a_television` (ignored, `tests/desktop/`)
draw it with the app's renderer and save pictures to `MINIMARC_SHOTS`.
