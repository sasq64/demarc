"""Where everything in the party hall is. Metres, Blender axes: X right, Y to the big screen, Z up, as seen from
the seat. The origin is the middle of the floor."""

HALL = (-20.0, 20.0, -22.0, 22.0, 0.0, 14.0)  # x0, x1, y0, y1, z0 and the eaves
RIDGE = 18.0
CHORD = 13.6  # the middle of each roof truss's lower chord
FRAMES = tuple(-16.5 + 5.5 * i for i in range(7))  # y of each roof truss and its two columns
COLUMN = (0.30, 0.45)  # out of the wall, along it

STAGE = (-12.0, 12.0, 17.0, 22.0, 0.0, 1.2)
DRAPE = (-15.0, 15.0, 21.7)  # x0, x1 and y of the black cloth behind the stage
# The big screen's origin is the middle of its picture, which faces -Y: where, and the picture's width and height.
SCREEN = ((0.0, 19.6, 7.5), (12.0, 9.0))
RIG = (16.5, 12.9, 13.0)  # the lighting truss over the stage's edge: y, z, half its length
ARRAYS = (9.6, 17.6, 11.6)  # the hung speakers: |x|, y, z of the top

# The tower in the middle of the hall, where the seat is: x0, x1, y0, y1 and the height of its deck.
TOWER = (-3.5, 3.5, -2.6, 1.5, 1.8)
STAIRS = (3.5, 4.45, -0.6, 0.4, 8)  # its landing (x0, x1, y0, y1), and the steps down to -Y
SEAT = (0.0, 0.2, TOWER[4] + 1.18)  # the eyes of someone at the tower's table, looking to +Y
TABLE = (1.8, 0.8, 0.72)  # every table: width, depth, height of the top's surface
# The seat's own table, as far from the eyes as the room's desk is: x0, x1, y0, y1 and its top.
DESK = (-0.9, 0.9, SEAT[1] + 0.48, SEAT[1] + 1.28, TOWER[4] + TABLE[2])
C64 = (SEAT[0], SEAT[1] + 0.54, DESK[4] + 0.0016)  # as in the room: the middle of its front edge

# The floor's tables stand in pairs, back to back, in rows across the hall: the y of each pair's near edge, and
# each block's left end and number of tables.
PAIRS = tuple(13.4 - 3.4 * k for k in range(11))
BLOCKS = ((-18.2, 2), (-13.2, 4), (-4.5, 5), (6.0, 4), (14.6, 2))
NO_MIDDLE = (-0.2, -3.6)  # the pairs whose middle block makes way for the tower
NEAR = 11.0  # within this of the seat things have all their parts, and tables more of the lightmap

FLOOR_VIEW = (5.25, -9.0, 1.7)  # someone standing in an aisle
# The other seat: the eyes of someone at a table of the middle block, which is bare too, as far from them and as
# far below as the tower's.
FLOOR_SEAT = (0.0, PAIRS[2] - 0.48, TABLE[2] + 0.46)

# The coloured light, baked: name, kind, where, where it shines to, watts, colour, cone in degrees.
TEAL, BLUE, RED, AMBER, MAGENTA, VIOLET = ((0.0, 0.55, 1.0), (0.05, 0.12, 1.0), (1.0, 0.06, 0.02), (1.0, 0.35, 0.05),
                                           (1.0, 0.05, 0.45), (0.35, 0.1, 1.0))


def wash():
    out = []
    x0, x1 = HALL[0] + 0.75, HALL[1] - 0.75
    for i, y in enumerate(FRAMES):
        # Up the columns and the brick, and from the trusses to the roof.
        low, high = ((RED, AMBER)[i % 2], (TEAL, BLUE, VIOLET)[i % 3])
        for side, x in ((-1, x0), (1, x1)):
            out.append((f"Up_{i}_{'LR'[side > 0]}", (x, y + 0.9, 0.25), (x + side * 0.55, y + 0.9, 9.0), 1700, low, 70))
            out.append((f"Roof_{i}_{'LR'[side > 0]}", (side * 9.0, y, CHORD - 0.3), (side * 5.0, y + 1.5, RIDGE), 3600, high, 110))
    y, z, half = RIG
    for k in range(10):
        x = -half + 1.3 + k * (2 * half - 2.6) / 9
        color = (MAGENTA, TEAL, BLUE, TEAL, VIOLET)[k % 5]
        # Past the screen's sides, onto the cloth and the stage.
        to = (x * 1.25 + (3.5 if x > 0 else -3.5), DRAPE[2], 4.0 + (k % 3) * 2.0)
        out.append((f"Rig_{k}", (x, y, z - 0.45), to, 2800, color, 38))
    # The aisles beside the middle block, as the floor of the hall in the photos: red from above.
    for i, y in enumerate(FRAMES[1:-1]):
        for x in (-5.25, 5.25):
            out.append((f"Aisle_{i}_{'LR'[x > 0]}", (x, y, CHORD - 0.3), (x, y + 0.5, 0.0), 1300, RED, 12))
    return out


WASH = wash()


def scene(x, y, z, seat=SEAT):
    """A point in minimarc's axes, whose origin is at the seat, as `room/plan.py` has it."""
    return [round(v, 6) for v in (x - seat[0], z - seat[2] + 0.01, seat[1] - y)]
