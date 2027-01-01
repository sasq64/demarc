"""Shared dimensions, in mm. X is along the wall, -Y out from it, Z up; the origin is on the wall, behind the frame's middle."""

import math

W, H, DEPTH = 1800.0, 1100.0, 50.0
FRAME = 70.0  # the width of its moulding
CANVAS = 24.0  # how far the canvas is off the wall
# The moulding across, from its outer edge: how far in, how far off the wall. An outer bevel, a flat, a cove, a bead, a lip.
PROFILE = [(0, 0), (0, 40), (8, 50), (22, 50), (34, 39), (50, 33), (54, 38), (62, 38), (FRAME, CANVAS)]
COVE = (3, 5)  # the points it is between: shaded smooth
CANVAS_W, CANVAS_H = W - 2 * FRAME, H - 2 * FRAME
CELL = 300.0  # the light is by the vertex

# The picture light. The bulb's place is that of PICTURE_LIGHT in ../recroom/plan.py.
BULB = (0.0, -160.0, H / 2 + 110.0)
HOOD_LEN, HOOD_R, HOOD_WALL = 450.0, 20.0, 1.5
HOOD_TILT = math.radians(25)  # its opening, from straight down toward the wall
HOOD_OPEN = (0.0, math.sin(HOOD_TILT), -math.cos(HOOD_TILT))
ARC = 6  # segments around the hood
TUBE_LEN, TUBE_R = 300.0, 8.0
PLATE = (70.0, 36.0, 5.0)  # on the frame's top, its middle at y = PLATE_Y
PLATE_Y = -25.0
ARM_R = 4.5
# The arm's middle line, a Bezier in (y, z), from the plate to the hood's back.
ARM = [(PLATE_Y, H / 2 + PLATE[2]), (PLATE_Y, H / 2 + 150.0), (-90.0, H / 2 + 165.0), (-147.0, H / 2 + 127.0)]
ARM_STEPS = 6

SIZE = 2048
# The atlas, in texels from its upper left corner: x, y, width, height.
CANVAS_AT = (4, 4, 2040, 1760)
LONG_AT = (4, 1776, 2040, 124)  # the top and bottom sides of the frame, along x
SHORT_AT = (4, 1912, 1246, 124)
HOOD_AT = (1262, 1912, 520, 60)
BRASS_AT = (1262, 1984, 520, 52)
WHITE_AT = (1794, 1912, 120, 60)
GLOW_AT = (1794, 1984, 120, 52)
# The picture is painted at this size and fitted to its chart.
PAINT = (2490, 1440)


def across():
    """How far along the profile each of its points is."""
    out = [0.0]
    for (a, b), (c, d) in zip(PROFILE, PROFILE[1:]):
        out.append(out[-1] + math.hypot(a - c, b - d))
    return out


def uv(x, y):
    return x / SIZE, 1 - y / SIZE


def arm(t):
    a, b, c, d = ARM
    s = 1 - t
    return tuple(s ** 3 * a[i] + 3 * s * s * t * b[i] + 3 * s * t * t * c[i] + t ** 3 * d[i] for i in range(2))


if __name__ == "__main__":
    print("bulb, m:", tuple(v / 1000 for v in BULB), "hood opens to", tuple(round(v, 4) for v in HOOD_OPEN))
    print("canvas chart:", CANVAS_AT[2] * CANVAS_AT[3] / SIZE ** 2)
