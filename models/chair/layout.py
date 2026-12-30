"""Shared dimensions, in metres. The sitter looks to +Y, Z up, origin on the floor under the swivel axis."""

import math

# Foot: a flat chrome ring, four rods to a column.
RING_R = (0.225, 0.26)
RING_T = 0.008
ROD_R = 0.006
ROD = ((0.24, 0.013), (0.12, 0.014), (0.05, 0.026), (0.02, 0.07), (0.013, 0.14))  # radius from the axis, z
COLUMN = (0.024, 0.10, 0.19)  # radius, z0, z1: fixed
SLEEVE = (0.03, 0.185, 0.275)  # turns with the seat
CAP = (0.034, 0.275, 0.288)
STRUT_R = 0.007
STRUTS = ((0.292, 0.20, 0.402), (0.296, -0.17, 0.468))  # where they meet the frame, +X side

# Frame tube, wrapped in leather, +X side from the middle of the top bar to under the seat's front.
TUBE_R = 0.015
BACK_ANGLE = 36.0  # from vertical
J = (-0.185, 0.48)  # y, z where the back meets the wing
BACK_LEN = 0.608
HALF_J, HALF_TOP = 0.305, 0.205


def back(u, off=0.0):
    """y, z on the back tubes' plane, u from J to the top bar; off is in front of it."""
    a = math.radians(BACK_ANGLE)
    return (J[0] - math.sin(a) * BACK_LEN * u + math.cos(a) * off, J[1] + math.cos(a) * BACK_LEN * u + math.sin(a) * off)


TUBE = (
    (0.0, *back(1.0)), (0.13, *back(1.0)), (0.185, *back(0.985)), (HALF_TOP + 0.005, *back(0.93)),
    (0.24, *back(0.7)), (0.272, *back(0.4)), (0.297, *back(0.12)), (HALF_J, *J),
    (0.313, -0.10, 0.502), (0.316, 0.02, 0.542), (0.312, 0.10, 0.562), (0.306, 0.148, 0.54),
    (0.30, 0.168, 0.475), (0.294, 0.19, 0.415), (0.282, 0.235, 0.40), (0.262, 0.29, 0.415),
    (0.225, 0.31, 0.422), (0.0, 0.31, 0.422),
)

# Sling: rows from under the front roll to over the top bar: centre (y, z), edge (x, y, z),
# and how high the padding stands over the tube as a bolster.
ROWS = (
    ((0.20, 0.378), (0.262, 0.20, 0.38), 0.0),
    ((0.30, 0.362), (0.236, 0.295, 0.366), 0.0),
    ((0.352, 0.42), (0.238, 0.342, 0.42), 0.0),
    ((0.312, 0.486), (0.25, 0.305, 0.478), 0.0),
    ((0.23, 0.462), (0.272, 0.228, 0.462), 0.0),
    ((0.17, 0.434), (0.292, 0.175, 0.462), 0.02),
    ((0.10, 0.413), (0.31, 0.118, 0.562), 0.13),
    ((-0.03, 0.395), (0.316, 0.0, 0.537), 0.155),
    ((-0.125, 0.412), (0.311, -0.11, 0.50), 0.145),
    ((-0.19, 0.455), (HALF_J, *J), 0.10),
    ((*back(0.2, -0.035),), (0.289, *back(0.2)), 0.06),
    ((*back(0.45, -0.035),), (0.265, *back(0.45)), 0.04),
    ((*back(0.7, -0.03),), (0.24, *back(0.7)), 0.03),
    ((*back(0.92, -0.015),), (0.213, *back(0.92)), 0.02),
    ((*back(1.0, 0.012),), (0.165, *back(1.0, 0.008)), 0.008),
)
NT, NS = 14, 38  # cells across and along
BULGE = 3.0  # how flat the middle of a row is
PAD = 0.065
BUTTON, PILLOW = 0.011, 0.006
TUFT_ROWS = (8, NS - 1)  # buttons lie on rows in between
SLING_LEN = 1.72  # for the textures' scale only

HEAD = (0.36, 0.165, 0.11, 0.78, 0.063)  # width, height along the back, thickness, u on the back, in front of the tubes
FLAP = (-0.175, 0.118, 0.14)  # y0, y1 along the wing, how far it hangs

# Atlas, pixels of a 1024 texture, y down: x0, y0, x1, y1.
TEX = 1024
UV_FRONT = (4, 4, 500, 1020)
UV_BACK = (508, 4, 828, 660)
UV_HEAD = (836, 4, 1020, 330)
UV_FLAP = ((836, 338, 1020, 496), (836, 504, 1020, 660))
UV_TUBE = (508, 668, 1020, 708)
TUBE_REPEAT = 0.8  # metres of tube over the strip
UV_CHROME = (516, 724, 628, 836)
UV_ALU = (652, 724, 764, 836)
