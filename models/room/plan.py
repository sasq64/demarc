"""Where everything in the room is. Metres, Blender axes: X right, Y to the
window wall, Z up, as seen from the seat. The origin is the middle of the floor."""

ROOM = (-1.5, 1.5, -1.8, 1.8, 0.0, 2.4)  # x0, x1, y0, y1, z0, z1
WALL = 0.25  # thickness of the window wall
SKIRTING = (0.07, 0.012)  # height, depth

# Each object's origin in the room, the turn about Z in degrees, and the box
# (x0, x1, y0, y1, z0, z1) around that origin that it must stay inside.
DESK_TOP = (1.40, 0.75, 0.72)  # width, depth, height of the top's surface
DESK = ((0.75, 1.415, 0.0), 0, (-0.70, 0.70, -0.375, 0.375, 0.0, 0.72))  # origin: floor, under the top's middle
BED = ((-1.01, -0.76, 0.0), 0, (-0.49, 0.49, -1.04, 1.04, 0.0, 0.95))  # head at -Y, its left side on the wall
LAMP = ((0.22, 1.62, 0.72), 0, (-0.12, 0.50, -0.45, 0.12, 0.0, 0.62))  # origin: under its base, on the desk; it reaches to +X and -Y
# The window's origin is the middle of the opening, in the plane of the wall's
# inner face; outside is +Y. Opening: width, height.
WINDOW = ((-0.60, 1.80, 1.50), 0, (1.00, 1.20))
RADIATOR = (-1.05, -0.15, 0.12, 0.72, 0.11)  # x0, x1, z0, z1, depth from the wall; part of the window model
# Its origin is on the floor, in the plane of its back, under the middle; it opens to +X.
BOOKCASE = ((-1.486, 1.26, 0.0), 0, (0.0, 0.28, -0.35, 0.35, 0.0, 1.79))
BOOK_SHELF = 1.112  # the top of the shelf that the books stand on
BOOMBOX = ((1.19, 1.59, 0.72), -10, (-0.25, 0.25, -0.07, 0.07, 0.0, 0.62))  # origin: under its middle, on the desk
DRIVE = ((1.17, 1.447, 0.72), 0, (-0.10, 0.10, -0.19, 0.22, 0.0, 0.10))  # the 1541; origin: under its middle, on the desk
RUG_T = 0.006
# What is pointed at to sit there and read: the bed up to its cover.
READ_HIT = (-1.47, -0.53, -1.76, 0.23, 0.0, 0.54)
# The lamp on the back wall, between the bed's head and there. Origin: the middle of its wall plate's back; it reaches to +Y.
WALL_LAMP = ((-0.58, -1.8, 1.55), 0, (-0.11, 0.11, 0.0, 0.50, -0.30, 0.15))
# The lamp that hangs in the window, before the curtains. Origin: on the ceiling, over its middle; it hangs to -Z.
WINDOW_LIGHT = ((-0.60, 1.60, 2.40), 0, (-0.06, 0.06, -0.06, 0.06, -0.95, 0.0))
WINDOW_SHADE = (-0.06, 0.06, -0.06, 0.06, -0.95, -0.67)  # what is pointed at to switch it
# The shelf over the desk, under Poster_05. Origin: on the window wall, the middle of its top's back edge; it reaches to -Y.
SHELF_TOP = (1.20, 0.38, 0.022)  # width, depth and thickness of its board: deep enough for a box of 5.25" floppies
SHELF = ((0.75, 1.80, 1.44), 0, (-0.60, 0.60, -0.38, 0.0, -0.26, 0.0))
# The nightstand, beside the bed's head with its back to the back wall. Origin: on the floor under its middle; turned, its front is to +Y.
NIGHTSTAND = ((-0.235, -1.566, 0.0), 180, (-0.297, 0.297, -0.25, 0.222, 0.0, 0.60))
# The flat part of its top, in the room, where things are put down.
NIGHTSTAND_TOP = (-0.514, 0.044, -1.77, -1.362, 0.57, 0.60)
# Drawers that slide: the part's root node, how far each comes out, and the way in the part's own axes.
DRAWERS = {"Desk": 0.45, "Nightstand": 0.27}
DRAWER_WAY = (0, -1, 0)
DOOR = (0.40, 1.20, 2.03)  # x0, x1, height, on the wall at y0; closed, part of the shell
# The waste bin, under the desk between its left legs and the knees. Origin: on the floor under its middle. Its mouth is the top of its box.
TRASH = ((0.29, 1.25, 0.0), 0, (-0.14, 0.14, -0.14, 0.14, 0.0, 0.30))

# The notice board on the window wall, under the shelf and between its brackets. Origin: on the wall, behind its middle; it reaches to -Y.
CORKBOARD = ((0.75, 1.80, 1.15), 0, (-0.40, 0.40, -0.016, 0.0, -0.25, 0.25))
CORK = (-0.378, 0.378, -0.008, -0.228, 0.228)  # where notes go on it, from its origin: x0, x1, y, z0, z1

# What stands on the desk, for sizes: (origin, box). Not part of any model here.
MONITOR = ((0.75, 1.36, 0.8945), (-0.178, 0.178, -0.01, 0.39, -0.1745, 0.144))  # origin: middle of the picture
C64 = ((0.75, 1.10, 0.7216), (-0.203, 0.203, 0.0, 0.205, 0.0, 0.075))  # origin: middle of its front edge
A1200 = ((0.75, 1.065, 0.72), (-0.246, 0.248, 0.0, 0.245, 0.0, 0.073))  # the same
SPECTRUM = ((0.75, 1.13, 0.72), (-0.117, 0.117, 0.0, 0.144, 0.0, 0.03))  # the same
ATARI800XL = ((0.75, 1.09, 0.72), (-0.188, 0.188, 0.0, 0.219, 0.0, 0.064))  # the same
ATARIST = ((0.75, 1.0405, 0.72), (-0.236, 0.238, 0.0, 0.293, 0.0, 0.061))  # the same; 292 deep, from the desk's edge to the monitors' fronts
MODELM = ((0.75, 1.085, 0.72), (-0.2435, 0.2435, 0.0, 0.245, 0.0, 0.049))  # the same, with the stub of its cable
PS2 = ((0.75, 1.55, 0.72), (-0.203, 0.203, -0.2015, 0.1985, 0.0, 0.102))  # origin: under its middle; the monitor stands on it

DESK_BOOK = ((0.33, 1.19, 0.72), 14)  # the book on the desk: the middle of its back cover, and its turn

SEAT = (0.75, 0.56, 1.18)  # the eyes of someone at the desk, looking to +Y
READ_SEAT = (-0.65, -0.95, 1.25)  # and of someone reading, on the edge of the bed
READ_TURN = -45  # of their view about Z, in degrees


def scene(x, y, z):
    """A point in minimarc's axes, whose origin is at the seat."""
    return [round(v, 6) for v in (x - SEAT[0], z - 1.17, SEAT[1] - y)]


def scene_box(x0, x1, y0, y1, z0, z1):
    return {"min": scene(x0, y1, z0), "max": scene(x1, y0, z1)}


# The lamp's light, from the lamp's origin: the bulb, the way it shines, the whole angle of its cone, the part of
# that which fades, its watts and colour, and its radius.
BULB = (0.229, -0.229, 0.471)
BULB_AIM = (0.195, -0.195, -0.961)
BULB_ANGLE, BULB_BLEND, BULB_SIZE = 116, 0.35, 0.03
BULB_WATTS, BULB_COLOR = 25, (1.0, 0.72, 0.42)
# The lamp's arms and shade, for pointing at it: both ends and the radius, from the same origin, and its foot.
LAMP_RODS = (
    ((0.0, 0.0, 0.08), (-0.066, 0.066, 0.428), 0.025),
    ((-0.066, 0.066, 0.428), (0.181, -0.181, 0.515), 0.025),
    (BULB, (0.213, -0.213, 0.548), 0.06),
)
LAMP_FOOT = (-0.095, 0.095, -0.095, 0.095, 0.0, 0.04)

# The other lights. The wall lamp's bulb, aim and whole angle from its origin, the window light's bulb from its own.
READ_BULB, READ_AIM, READ_ANGLE = (0.0, 0.400, -0.0685), (0.0, 0.2588, -0.9659), 114
READ_WATTS, NIGHT_WATTS = 25, 10
READ_BLEND, READ_SIZE = 0.3, 0.025
NIGHT_BULB = (0.0, 0.0, -0.83)
STREET_COLOR, READ_COLOR, NIGHT_COLOR = (1.0, 0.45, 0.1), (1.0, 0.72, 0.42), (1.0, 0.45, 0.15)
# A lightmap has no colour of its own: each is one light, to be multiplied by this.
LIGHT_COLORS = {"lamp": BULB_COLOR, "street": STREET_COLOR, "read": READ_COLOR, "night": NIGHT_COLOR}

# What throws the shadows and bounces of what moves, in minimarc: boxes in the room, their linear colours, and
# the metres between the points that are lit. The first is the desk's top, which things are put down on.
WALLS = (0.66, 0.56, 0.40)
PINE = (0.48, 0.21, 0.04)
BLOCKS = (
    ((0.05, 1.45, 1.04, 1.79, 0.69, 0.72), PINE, 0.035),
    # Its drawers, the bed, the shelf and the bookcase, which is the last
    ((1.065, 1.425, 1.085, 1.75, 0.01, 0.69), PINE, 0.1),
    ((-1.45, -0.55, -1.74, 0.21, 0.17, 0.49), (0.42, 0.29, 0.20), 0.15),
    ((0.15, 1.35, 1.42, 1.80, 1.418, 1.44), PINE, 0.1),  # the shelf's board
    ((-0.52, 0.05, -1.78, -1.355, 0.01, 0.59), (0.60, 0.61, 0.58), 0.1),  # the nightstand
    ((-1.486, -1.206, 0.91, 1.61, 0.0, 1.79), PINE, 0.15),
)
# What else things are put down on, besides the desk and the floor: x0, x1, y0, y1, z.
RESTS = (
    (-1.45, -0.55, -1.74, 0.21, 0.53),  # the bed
    *((-1.478, -1.206, 0.928, 1.592, z) for z in (0.098, 0.436, 0.774, BOOK_SHELF, 1.45, 1.79)),  # the bookcase
)

# Where disk boxes stand on the shelf over the desk, as a rest.
BOX_SHELF = (0.15, 1.35, 1.42, 1.80, 1.44)

# name, wall, centre along the wall (y for left and right, x for front and
# back), centre z, width, height, tilt in degrees.
POSTERS = (
    ("Poster_01", "left", -1.10, 1.45, 0.61, 0.91, 1.0),
    ("Poster_02", "left", -0.28, 1.52, 0.61, 0.91, -1.5),
    ("Poster_03", "left", 0.62, 1.50, 0.42, 0.59, 2.0),
    ("Poster_05", "front", 0.78, 1.76, 0.91, 0.61, 0.8),
    ("Poster_06", "right", 1.32, 1.52, 0.42, 0.59, -1.0),
    ("Poster_07", "right", 0.35, 1.45, 0.61, 0.91, 0.5),
    ("Poster_08", "right", -0.55, 1.50, 0.61, 0.91, -2.0),
    ("Poster_09", "right", -1.35, 1.58, 0.42, 0.59, 1.5),
    ("Poster_10", "back", -0.15, 1.50, 0.61, 0.91, -1.0),
    ("Poster_11", "back", -1.00, 1.55, 0.42, 0.59, 1.2),
)
