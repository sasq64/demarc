"""Shared dimensions, in mm. The bin stands on z=0, its axis is Z, the sheet's seam is at +Y."""

import math

SEG = 32
HEIGHT, TOP_R = 300.0, 135.0
FLOOR_Z = 6.0  # the bottom's inside
WO = (0.9954, -0.0953)  # the normal of the outer wall
WI = (-0.9957, 0.0931)  # and of the inner
# r, z, the normal's r and z, and how much of the atlas the stretch to the next point gets for its length.
# Up the outside, over the rolled rim, down the inside and in to the middle of the bottom.
PROFILE = [
    (103.5, 0, 0.95, -0.3, 3),
    (106.5, 4, 1, 0, 3),  # the foot's bead
    (104.5, 9, *WO, 1),
    (131.5, 291, *WO, 3),
    (135, 294, 0.8, -0.6, 3),  # the rim: a bead of 4 mm about (131, 296)
    (135, 298, 0.8, 0.6, 3),
    (132, 300, 0.15, 1, 3),
    (129, 298.5, -0.8, 0.6, 3),
    (129, 291, *WI, 1),
    (103, 13, *WI, 2),
    (99, FLOOR_Z, 0, 1, 0.5),
    (0, FLOOR_Z, 0, 1, 0),
]
INSIDE = 7  # the first point of the inside
STRIP = (0.02, 0.98)  # v of the profile in the atlas; u is the turn about the axis, from the seam
U0, U1 = 0.01, 0.99


def vs():
    """v in the atlas of each point of the profile."""
    d = [math.dist(a[:2], b[:2]) * a[4] for a, b in zip(PROFILE, PROFILE[1:])]
    return [STRIP[0] + (STRIP[1] - STRIP[0]) * sum(d[:i]) / sum(d) for i in range(len(PROFILE))]
