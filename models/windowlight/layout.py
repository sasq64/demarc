"""Shared dimensions, in mm. The ceiling is z=0 and the lamp hangs to -Z, its axis is Z."""

import math

SEG_SHADE, SEG_CANOPY, SEG_SMALL, SEG_CORD = 16, 16, 8, 6
# r, z: the canopy against the ceiling, open above
CANOPY = [(50, 0), (49, -4), (40, -12), (24, -18), (7, -20)]
GRIP = [(7, -20), (7, -28), (4.5, -33), (2.5, -33)]
CORD_R = 2.5
SHADE_R, SHADE_TOP, SHADE_RIM = 50.0, -675.0, -950.0
SHOULDER = 8.0  # the radius where the top meets the wall
SHOULDER_DEG = (30.0, 60.0)
WALL = 3.0  # the rim's thickness
PLATE_Z = SHADE_RIM + 40.0  # the opal plate that shuts the shade, above the rim
COLLAR = [(2.5, -663), (5, -663), (9, -668), (9, SHADE_TOP)]
CORD = [(CORD_R, GRIP[-1][1]), (CORD_R, COLLAR[0][1])]
GLOW_Z = -830.0  # the origin of WindowLight_Glow: the bulb


def shade():
    """r, z of the shade as a closed shell: the plate's middle, the inner wall, the rim, the wall, the top."""
    ri = SHADE_R - WALL
    p = [(0, PLATE_Z), (ri, PLATE_Z), (ri, SHADE_RIM), (SHADE_R, SHADE_RIM), (SHADE_R, SHADE_TOP - SHOULDER)]
    for a in SHOULDER_DEG:
        t = math.radians(a)
        p.append((SHADE_R - SHOULDER * (1 - math.cos(t)), SHADE_TOP - SHOULDER * (1 - math.sin(t))))
    return p + [(SHADE_R - SHOULDER, SHADE_TOP), (0, SHADE_TOP)]


SHADE_MATS = ["opal", "opal"] + ["orange"] * 6
# v of each strip in the atlas; u is the turn about the axis
STRIPS = {"shade": (0.40, 0.985), "canopy": (0.22, 0.37), "grip": (0.15, 0.20), "collar": (0.08, 0.13), "cord": (0.012, 0.05)}
