"""Shared dimensions, in mm. X right, Y forward (the cable's end), Z up from the
seam between the two halves; REST turns that to stand on the table."""

import math

W, Y = 34.8, 55.3  # half the size of the case
CORNER = 6.5

# The top: height of the wall, then the corners of the plateau
LIP = 7.2
REAR = (22.3, -26.0, 17.6)  # half width, y, z
KINK = (22.3, 35.2, 14.4)


def plateau(y):
    return REAR[2] + (KINK[2] - REAR[2]) * (y - REAR[1]) / (KINK[1] - REAR[1])


def surface(y):
    """The top's height along the middle."""
    if y <= KINK[1]:
        return plateau(y)
    return KINK[2] + (LIP - KINK[2]) * (y - KINK[1]) / (Y - KINK[1])


# Openings and buttons, on the right: x0, x1, y0, y1
OPENING = (4.7, 21.1, 18.3, 47.0)
BUTTON = (5.1, 20.7, 18.9, 46.6)
BUTTON_TOP = (5.9, 20.1, 22.2, 45.8)
BUTTON_Z = (17.9, 13.8)  # at the top's rear and front
HINGE = (12.9, 5.0, 13.0)
PRESS = math.radians(1.6)  # turns the front down by 1.1 mm


def button_z(y):
    a, b = BUTTON_TOP[2:]
    return BUTTON_Z[0] + (BUTTON_Z[1] - BUTTON_Z[0]) * (y - a) / (b - a)


# The bottom: the flange, then a tub that gets deeper to the rear
FLANGE = 6.0
TUB = (0.5, 10.3)  # its depth at the front and the rear
SLOPE = (TUB[1] - TUB[0]) / (2 * Y)


def tub(y):
    return TUB[0] + SLOPE * (Y - y)


def floor(y):
    return -FLANGE - tub(y)


REST = math.atan(SLOPE)
STAND = 1.0  # from the floor to the table: what the pads stick out

TAB = (16.5, 46.0)  # half width, y0
SCREWS, SCREW_Y, SCREW_R = (-12.6, 12.6), 49.4, 3.0
PORT = (9.2, 4.4)  # where the cable goes in: half width, half height

# Underneath. x is to the right seen from below, y forward
PAD = (17.4, 28.3, 35.7)  # half width, y0, y1
PAD_FRAME = (18.2, 27.2, 36.7)
LABEL = (25.7, 9.4, 24.7)
RING = (0.0, -15.2)  # the ball's middle
RING_R, DISC_R, HOLE_R = 22.6, 18.4, 7.3
RING_TAIL, TAIL_ANGLE = 26.7, 28.5
ARC = (18.9, 25.7, 31.5)  # the rear pad: radii, half its angle
BOSS, PAD_H = 0.5, 1.0
BALL_R = 11.0
