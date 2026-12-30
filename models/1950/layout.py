"""Shared dimensions, in mm. X right, Y back (0 = the front face), Z up from
the table. +X is on the right seen from the front."""

# The picture, as minimarc's SCREEN_SIZE: its plane, middle and half size
SCREEN_Y, SCREEN_Z = 16.0, 210.0
SCREEN = (133.0, 99.75)
SCREEN_R = 11.0
GLASS_DEPTH, GLASS_MARGIN = 4.0, 3.0

SIZE = (370.0, 360.0, 385.0)  # the service manual's, with the stand
HW = 185.0
CAB = (48.0, 360.0)  # the cabinet's bottom and top
FRONT_D = 50.0  # where the front shell ends
MID_D = 95.0  # where the back shell starts, flush but with its bottom corners cut
BAND_D = 138.0  # where the front section ends and the back steps in
DEPTH = 385.0
STEP = 8.0  # how much narrower the back is
COLLAR = (347.0, 164.0)  # z of the ledge behind the step, y where it ends
SLOPE = (333.0, 170.0)  # z and y where the slope with the holes starts
REAR = (168.0, 50.0, 284.0)  # the rear face: half width, z0, z1
BOTTOM_CHAMFER = 25.0
TOP_CHAMFER = ((16.0, 8.0), (3.0, 3.0))  # x and z of the slope's edge, at its start and at the rear


def half_width(y):
    if y <= BAND_D:
        return HW
    return HW - STEP + (REAR[0] - HW + STEP) * (y - BAND_D) / (DEPTH - BAND_D)


def bottom(y):
    return CAB[0] if y <= BAND_D else REAR[1]


def top(y):
    if y <= BAND_D:
        return CAB[1]
    if y <= COLLAR[1]:
        return COLLAR[0]
    if y < SLOPE[1]:
        return COLLAR[0] + (SLOPE[0] - COLLAR[0]) * (y - COLLAR[1]) / (SLOPE[1] - COLLAR[1])
    return SLOPE[0] + (REAR[2] - SLOPE[0]) * max(y - SLOPE[1], 0) / (DEPTH - SLOPE[1])


def top_chamfer(y):
    if y <= COLLAR[1]:
        return (8.0, 8.0)
    k = max(y - SLOPE[1], 0) / (DEPTH - SLOPE[1])
    return tuple(a + (b - a) * k for a, b in zip(*TOP_CHAMFER))


# Loops of the front: half width, z0, z1
FRAME = (155.5, 90.0, 331.0)
FRAME_LIP = 9.0
FRAME_R = 5.0
FRAME_Y = 1.5
OPENING = (137.0, 109.0, 311.0)
OPEN_Y = 9.5
OPEN_R = 12.0

LIP_Z = 63.0  # the groove over the lower strip
LIP_LEAN = 18.0  # degrees the strip leans back under it
BADGE = (-139.0, -75.0, 67.5, 82.5)
LEGEND = (52.0, 81.0, 69.8, 65.4)  # x0, x1, z of its two rows
SQUARES = ((67.5, (40, 96, 190)), (73.5, (232, 160, 40)), (79.5, (60, 150, 60)))
DOTS = ((61.0, 67.5, 73.5, 79.5), 57.0)
POWER_SIGN = (119.5, 70.2)
LED = (131.8, 70.6, 3.6, 1.1)  # centre x, z, width, height
BUTTON = (105.5, 134.0, 50.0, 62.0)

# The right side's panel in the band: y0, y1, z0, z1; its door; the two windows
SIDE_PANEL = (51.5, 127.0, 189.0, 313.0)
DOOR = (76.0, 123.0, 196.0, 281.0)
WINDOWS = ((84.0, 301.0), (84.0, 290.0))  # y, z of the green ones, labels beside
LATCH = (79.0, 238.0)

# The stand
BASE = (146.0, 0.0, 320.0, 20.0, 26.0)  # half width, y0, y1, height of the edge, corner radius
TURRET = (157.0, 72.0)  # y of its middle, radius

# The rear face, seen from behind: -x, z
LABELS = ((-104.0, 106.0, 185.0, 239.0), (-93.0, -28.0, 87.0, 107.0), (15.0, 97.0, 81.0, 107.0))
SWITCH = (140.0, 196.0)  # x, z: TTL / ANALOG
INLET = (-139.0, 111.0, 27.0, 33.0)  # x, z, width, height
GROMMET = (129.0, 100.0, 39.0, 37.0)  # the plate's x, z, width, height
CABLE = (127.0, 95.0)
RECESS = (-101.0, 104.0, 62.0, 106.0)  # the step along the bottom: x0, x1, z0, z1 (as seen: -x)
SCREWS = ((142.0, 240.0), (-137.0, 168.0), (138.0, 72.0), (-134.0, 72.0), (125.0, 112.0))

# The grid of holes on the slope behind the ledge
GRID = (108.0, 181.0, 368.0, 4.6)  # half width, y0, y1, pitch
CLIPS = (120.0, 151.0)  # |x|, y of the two on the ledge
