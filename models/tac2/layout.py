"""Shared dimensions, in mm. X right, Y away from the user (where the cable
leaves), Z up from the table. The stick stands over the origin."""

import math

W, CORNER = 54.5, 20.5  # half the base, and its corners seen from above
BASE_Y = -3.5  # the base's middle: the plate sits to the rear of it
H = 38.0  # the top of the base
ROUND = 10.0  # the top's edge
BOTTOM = 1.0  # what the feet lift it
SEAM = 10.0  # where the halves meet
STEP, TAPER = 1.2, 1.0  # the lower half stands back, and more at the bottom

PLATE, PLATE_R = 34.3, 6.5  # half the metal plate, its corners
PLATE_EDGE = .8  # the band of triangles at its edge, wider than a texel of what is metal
# The dome in the plate: radius, height over the plate
DOME = ((12.0, 13.2), (13.6, 13.2), (14.6, 12.8), (15.4, 11.9), (18.0, 8.4), (20.8, 4.6), (22.8, 2.7), (25.4, 1.3), (28.4, .4), (31.5, 0))
DOME_H = DOME[0][1]
MARKS = (15.9, 21.6)  # the T marks, by radius
ARROW = (24.5, 31.0)  # the dashes that point away from the user

BUTTON = (31.1, 28.9)  # the right one's middle
BUTTON_R, BEZEL_R, BEZEL_H = 10.6, 13.0, 1.0
BUTTON_H = 3.1
PRESS = 1.8

PIVOT = H - 4.0  # the stick turns about (0, 0, PIVOT)
BOOT_R = math.hypot(12.9, H + DOME_H - PIVOT)  # a ball about the pivot that fills the dome's hole
COLLAR_R, COLLAR_H = 6.6, 2.0
SHAFT_R = 5.5
BALL_R = 17.5
BALL_Z = H + 60.7
NECK_R, NECK_H = 8.2, 2.6
TILT = math.radians(14)

FOOT, FOOT_R = 40.0, 5.5
LOGO = (-29.9, -40.5, 14.1, 4.7)  # Suncom's oval: middle, half its length and width

# Clips and what each does to the stick: its top goes to (x, y)
WAYS = dict(Up=(0, 1), UpRight=(1, 1), Right=(1, 0), DownRight=(1, -1), Down=(0, -1), DownLeft=(-1, -1), Left=(-1, 0), UpLeft=(-1, 1))


def tilt_axis(x, y):
    """The axis to turn the stick about by TILT, to lean it towards (x, y)."""
    n = math.hypot(x, y)
    return (-y / n, x / n, 0.0)

SCREWS = ((0.0, BASE_Y + 31.0), (-29.0, BASE_Y - 27.0), (29.0, BASE_Y - 27.0))  # guessed
