"""Shared dimensions, in mm. The lamp stands on z=0, its axis is Z, the cord leaves to -X."""

import math

SEG_FOOT, SEG_SHADE = 12, 16
# r, z: the foot, its stem and the collar under the shade; open below
FOOT = [(60, 0), (60, 7), (56, 11), (40, 15), (23, 30), (17, 50), (17, 72), (23, 85)]
RIM_Z, RIM_R, RIM_H = 85.0, 82.0, 3.0  # the white plate that closes the shade below, and its lip
SHADE_R = 80.0
DOME = 90.0  # the shade's height above the lip: half an ellipse
DOME_DEG = (13.0, 26.0, 39.0, 52.0, 65.0, 78.0)
GLOW_Z = 125.0  # the origin of NightLight_Glow: the bulb
TOP = RIM_Z + RIM_H + DOME

CORD_R = 2.6
CORD = [(-57, 0), (-68, 2), (-80, 6), (-90, 7)]  # x, y: ends at the box's side


def shade():
    """r, z of the shade with its plate, from the middle of the underside to the top."""
    z0 = RIM_Z + RIM_H
    p = [(0, RIM_Z), (RIM_R, RIM_Z), (RIM_R, z0), (SHADE_R, z0)]
    for a in DOME_DEG:
        p.append((SHADE_R * math.cos(math.radians(a)), z0 + DOME * math.sin(math.radians(a))))
    return p + [(0, TOP)]


SHADE_MATS = ["opal", "white", "white"] + ["orange"] * 7
# v of each strip in the atlas; u is the turn about the axis
STRIPS = {"shade": (0.40, 0.985), "foot": (0.08, 0.37), "cord": (0.012, 0.05)}
