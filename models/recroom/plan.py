"""Where everything in the rec room is. Metres, Blender axes: X right (east),
Y north, Z up. The origin is the middle of the floor. A blockout: sizes and
places only."""

ROOM = (-3.8, 3.8, -2.6, 2.6, 0.0, 2.25)  # x0, x1, y0, y1, z0, z1
WALL = 0.2
SLAB = 0.25  # between the ceiling and the floor above
SKIRTING = (0.07, 0.012)

# The stair runs up to the east along the south wall, to a door in the east wall.
STAIR_W = 0.9
RISERS = 13
RISE = (ROOM[5] + SLAB) / RISERS
TREAD = 0.26
STAIR_X0 = ROOM[1] - (RISERS - 1) * TREAD  # the first riser
STAIR_Y = (ROOM[2], ROOM[2] + STAIR_W)
STAIR_WALL_X = 1.0  # east of this the ceiling is open over the stair
CUPBOARD = (1.55, 3.71, 3)  # x0, x1 and number of the doors in the side under the stair
SHAFT_TOP = ROOM[5] + SLAB + 2.1
# The room lights' switch, on the south wall by the foot of the stair. Origin: the middle of its plate's back; it reaches to +Y.
LIGHT_SWITCH = ((0.25, ROOM[2], 1.10), 0)
RAIL_H = 0.9

# Each piece: its origin in the room, the turn about Z in degrees, and its size
# (width, depth, height). The origin is on the floor under its middle and the
# front, where one stands or sits to use it, is -Y before the turn.
DESK = ((-2.9, ROOM[3] - 0.385, 0.0), 0, (1.40, 0.75, 0.72))  # ../desk, as far from its wall and its seat as in ../room
DESK_CHAIR = ((-2.9, 1.42, 0.0), 0, (0.44, 0.46, 0.86))  # ../recchair: the sitter looks to +Y
SEAT = (-2.9, ROOM[3] - 0.385 - 0.855, 1.18)  # the eyes of someone at the desk, looking to +Y
DESK_LAMP = ((-3.43, ROOM[3] - 0.18, 0.72), 0)  # ../lamp, under its base; it reaches to +X and -Y

TV_STAND = ((ROOM[0] + 0.27, -0.5, 0.0), 90, (1.40, 0.50, 0.55))  # ../rectables
TV = ((ROOM[0] + 0.27, -0.5, 0.55), 90, (0.76, 0.45, 0.52))  # ../tv27, on the stand
SOFA = ((-1.05, -0.5, 0.0), -90, (2.10, 0.90, 0.80))  # ../sofa
SOFA_SEAT = (-1.15, -0.5, 1.05)  # the eyes of someone on it, looking to -X
COFFEE_TABLE = ((-2.25, -0.5, 0.0), 90, (1.20, 0.60, 0.42))
END_TABLE = ((-1.05, 0.85, 0.0), 0, (0.50, 0.50, 0.50))

# ../bookcase, 0.70 x 0.28 x 1.79: its origin is in the plane of its back and it opens to +X before the turn.
BOOKCASE_GAP = 0.014
BOOKCASES = (
    ((ROOM[0] + BOOKCASE_GAP, -1.60, 0.0), 0),  # either side of the TV
    ((ROOM[0] + BOOKCASE_GAP, 0.60, 0.0), 0),
    ((-2.70, ROOM[2] + BOOKCASE_GAP, 0.0), 90),  # the south wall, behind the sofa's end
    ((-1.95, ROOM[2] + BOOKCASE_GAP, 0.0), 90),
    ((-1.20, ROOM[2] + BOOKCASE_GAP, 0.0), 90),
)

GAME_TABLE = ((2.1, 0.5, 0.0), 0, (1.10, 1.50, 0.74))
CHAIR = (0.44, 0.46, 0.86)  # seat at 0.45
CHAIR_OUT = (0.72, 0.92)  # from the table's middle to a chair's, in X and in Y
GAME_CHAIRS = tuple(
    ((GAME_TABLE[0][0] + dx * CHAIR_OUT[0], GAME_TABLE[0][1] + dy * CHAIR_OUT[1], 0.0), turn)
    for dx, dy, turn in ((0, -1, 0), (1, 0, 90), (0, 1, 180), (-1, 0, -90))
)
GAME_SHELF = ((2.1, ROOM[3] - 0.22, 0.0), 0, (1.60, 0.40, 0.85))  # ../gameshelf: board games

# ../reclamps. Each lamp's origin and where its bulb is.
PENDANT = ((2.1, 0.5, ROOM[5]), (2.1, 0.5, 1.45))  # hangs from the ceiling over the game table; its rim at 1.35
TABLE_LAMP = ((-1.05, 0.85, 0.50), (-1.05, 0.85, 0.88))  # on the end table
FLOOR_LAMP = ((-3.45, -2.28, 0.0), (-3.45, -2.28, 1.45))  # the corner between the bookcases
STAIR_LIGHT = ((2.4, ROOM[2], 3.75), (2.4, ROOM[2] + 0.12, 3.75))  # on the south wall of the stair's shaft

# ../painting, on the north wall between the desk and the games shelf. Origin: the middle of its back; it reaches to -Y.
# Size over the frame: width, height, depth.
PAINTING = ((-0.45, ROOM[3], 1.40), 0, (1.80, 1.10, 0.05))
PICTURE_LIGHT = (-0.45, ROOM[3] - 0.16, 2.06)  # the bulb of the lamp over it

WARM = (1.0, 0.62, 0.32)
# The lightmap's channels in their order, each grey, and the colour its light has. `room` is every lamp but the two
# after it, switched as one; `tv` is the television's glow, white here and to be tinted by its picture.
LIGHT_COLORS = {"room": WARM, "lamp": (1.0, 0.72, 0.42), "tv": (1.0, 1.0, 1.0), "sofa": WARM}

# Drawers that slide: the part's root node, how far each comes out, and the way in the part's own axes.
DRAWERS = {"Desk": 0.45}
DRAWER_WAY = (0, -1, 0)


def scene(x, y, z):
    """A point in minimarc's axes, whose origin is at the seat."""
    return [round(v, 6) for v in (x - SEAT[0], z - 1.17, SEAT[1] - y)]


def scene_box(x0, x1, y0, y1, z0, z1):
    return {"min": scene(x0, y1, z0), "max": scene(x1, y0, z1)}


def around(at, box):
    """A box given from a place, in the room."""
    return tuple(at[i // 2] + v for i, v in enumerate(box))


MONITOR = (DESK[0][0], DESK[0][1] - 0.055, 0.8945)  # the middle of the picture on the desk, as in ../room
# The television's picture: its middle in the room, its width and height. It faces +X.
TV_PICTURE = ((TV[0][0] + 0.2165, TV[0][1] - 0.066, TV[0][2] + 0.268), 0.518, 0.390)

# Where else one sits: what is pointed at, the eyes, the turn of the view about Z in degrees, and whether the
# lamp by the sofa goes on there.
SITS = (
    (around(SOFA[0], (-0.45, 0.45, -1.05, 1.05, 0.0, 0.80)), SOFA_SEAT, 90, True),
    *((around(at, (-0.23, 0.23, -0.23, 0.23, 0.0, 0.86)), (at[0], at[1], 1.18), turn, False) for at, turn in GAME_CHAIRS),
)
# What is pointed at to leave: the lower steps of the stair.
STAIR_HIT = (STAIR_X0, STAIR_X0 + 6 * TREAD, STAIR_Y[0], STAIR_Y[1], 0.0, 1.20)
# What is pointed at to get back to the desk: it with its chair, up to the monitor's top.
DESK_HIT = (DESK[0][0] - 0.70, DESK[0][0] + 0.70, DESK_CHAIR[0][1] - 0.23, DESK[0][1] + 0.375, 0.0, 1.15)

# The lightmap's channels as the app has them: the desk lamp first, then what is switched, each with what is
# pointed at for that. The television's has none and follows its picture.
CHANNELS = {
    "lamp": None,
    "tv": None,
    "sofa": around(TABLE_LAMP[0], (-0.16, 0.16, -0.16, 0.16, 0.0, 0.56)),
    "room": around(LIGHT_SWITCH[0], (-0.06, 0.06, 0.0, 0.04, -0.08, 0.08)),
}
# How much of the light on a top, as its lightmap has it, is on what stands there: not all of that faces up.
AMBIENT = 1.5
# The tops that things are put down on, besides the desk's: the game table, the coffee table and the end table.
TABLES = (
    around(GAME_TABLE[0], (-0.55, 0.55, -0.75, 0.75, 0.70, 0.74)),
    around(COFFEE_TABLE[0], (-0.30, 0.30, -0.60, 0.60, 0.375, 0.42)),
    around(END_TABLE[0], (-0.25, 0.25, -0.25, 0.25, 0.46, 0.50)),
)
TV_GAIN = 1.0  # the television's light for a white picture, times its map
ROOM_LIGHT = (PICTURE_LIGHT, 40)  # where the room's light comes from for what is on the desk, and its watts
SOFA_BULB = (TABLE_LAMP[1], (0.0, 0.0, -1.0), 300, 0.3, 40, 0.05)  # at, aim, whole angle, blend, watts, radius

# What throws the shadows and bounces of what moves, in minimarc: boxes in the room, their linear colours, and
# the metres between the points that are lit. The first is the desk's top, which things are put down on; the last
# is the bookcase nearest the desk.
WALLS = (0.15, 0.055, 0.02)
PINE = (0.48, 0.21, 0.04)
WALNUT = (0.07, 0.025, 0.008)
_D = DESK[0]
BLOCKS = (
    (around(_D, (-0.70, 0.70, -0.375, 0.375, 0.69, 0.72)), PINE, 0.035),
    (around(_D, (0.315, 0.675, -0.33, 0.335, 0.01, 0.69)), PINE, 0.1),  # its drawers
    (around(SOFA[0], (-0.45, 0.45, -1.05, 1.05, 0.05, 0.45)), (0.48, 0.24, 0.03), 0.15),
    (around(GAME_TABLE[0], (-0.55, 0.55, -0.75, 0.75, 0.70, 0.74)), WALNUT, 0.15),
    (around(COFFEE_TABLE[0], (-0.30, 0.30, -0.60, 0.60, 0.375, 0.42)), WALNUT, 0.15),
    (around(BOOKCASES[1][0], (0.0, 0.28, -0.35, 0.35, 0.0, 1.79)), PINE, 0.15),
)
# What else things are put down on, besides the desk and the floor: x0, x1, y0, y1, z. The game table, then that bookcase.
RESTS = (
    around(GAME_TABLE[0], (-0.55, 0.55, -0.75, 0.75))[:4] + (0.74,),
    *(around(BOOKCASES[1][0], (0.008, 0.28, -0.332, 0.332))[:4] + (z,) for z in (0.098, 0.436, 0.774, 1.112, 1.45, 1.79)),
)
