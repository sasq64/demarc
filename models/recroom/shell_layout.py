"""Sizes of the rec room's shell that plan.py does not have. Metres; the atlas in pixels."""

import plan as P

X0, X1, Y0, Y1, Z0, Z1 = P.ROOM
CELL = 0.3  # the light grid
TOP = P.SHAFT_TOP
UPPER = Z1 + P.SLAB  # the floor above

PANEL_TILE = 2.44  # two sheets of 1.22
PANEL_SHEETS = ((152, 102, 203, 127, 178, 102, 203, 153), (127, 203, 102, 178, 152, 203, 102, 153))  # mm between grooves
CARPET_TILE = 2.0
CEIL_TILE = 1.2  # 2 x 2 tiles
CEIL_OFF = (0.2, 0.4)

# the stair
SY0, SY1 = P.STAIR_Y
SX0 = P.STAIR_X0
SLOPE = P.RISE / P.TREAD
STRING_T = 0.045
STRING_UP, STRING_DOWN = 0.05, 0.30  # over and under the line of the nosings
SIDE_Y = SY1 - 0.02  # the panelling under the string
STEP_Y1 = SY1 - STRING_T
NOSING = ((0.0, -0.040), (-0.016, -0.030), (-0.022, -0.013), (-0.014, 0.0))  # from the riser's top, x and z

RAIL_Y = SY1 - 0.025
RAIL_W, RAIL_D = 0.05, 0.05
NEWEL = 0.09
NEWEL_H = P.RISE + P.RAIL_H + 0.12
BALUSTER = ((0.0, 0.016), (0.07, 0.016), (0.085, 0.022), (0.10, 0.013), (0.14, 0.019), (0.45, 0.023), (0.78, 0.014),
            (0.86, 0.021), (0.885, 0.013), (0.92, 0.016), (1.0, 0.016))  # height as a share, radius
BALUSTER_SEG = 8

# the cupboard doors: they lie on the panelling
GAP = 0.003
DOOR_Z0 = 0.09
DOOR_T = 0.018
DOOR_DROP = STRING_DOWN + 0.05  # from the nosings down to a door's top
FRAME, FRAME_TOP = 0.07, 0.078
PANEL_IN, CHAMFER, ROUND = 0.006, 0.008, 0.002
LAP = 0.015  # of a door over the opening's edge
RECESS = 0.38

# the door at the top of the stair
UP_DOOR = (SY0 + 0.05, SY1 - 0.05, UPPER, UPPER + 2.0)  # y0, y1, z0, z1
UP_DOOR_T = 0.012
CASING = (0.07, 0.02)


def nose(x):
    return P.RISE + (x - SX0) * SLOPE


def door_top(x):
    return nose(x) - DOOR_DROP


def doors():
    xs, xe, n = P.CUPBOARD
    w = (xe - xs) / n
    return [(xs + i * w + GAP / 2, xs + (i + 1) * w - GAP / 2) for i in range(n)]


ATLAS = 2048
DOOR_PX = 750  # per metre
UP_DOOR_PX = 500
# x, y, w, h
REGIONS = {
    "door3": (2, 4, 540, 1500),
    "door2": (548, 4, 540, 1100),
    "door1": (1096, 4, 540, 700),
    "updoor": (1644, 4, 400, 1000),
    "black": (1100, 1300, 64, 64),
    "light": (0, 1512, 2048, 60),  # strips: 1000 px per metre, the grain along x
    "dark": (0, 1584, 2048, 460),
}
STRIP_PX = 1000
STRIP_LEN = ATLAS / STRIP_PX
