"""Shared dimensions, in mm, and the texture atlas. X right, Y back (0 = the
front panel's face), Z up from the table. The front is -Y."""

import math
import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
import atlas

SIZE = 4096  # the base colour; normals and occlusion are half of it
W, D, H = 188.0, 304.8, 88.9  # the owner's guide: 7.40 x 12.00 x 3.50 inches
HW = W / 2
FOOT = 3.0  # the case's bottom
SEAM = 43.0  # where the shells meet
STEP = 1.0  # the upper shell stands out over the lower
CHAMFER_TOP, CHAMFER_BOTTOM = 5.0, 8.0  # the long edges, cut at 45 degrees

BACK_CHAMFER = 4.0  # the lower shell's bottom edge at the back

# The brown front panel, the aluminium band behind it, then the cream shells
PANEL_Z = 20.0  # the ledge under its face; below it the panel slopes back, and the power switch's pod stands there
PANEL_BEVEL = 5.0
PANEL_D = 22.0
BAND_D = 41.0  # the band ends here

# The front panel's face and what is sunk into it: x0, x1, z0, z1, depth
FACE = (-HW + PANEL_BEVEL, HW - PANEL_BEVEL, PANEL_Z, H - PANEL_BEVEL)
INSET = (-73.0, 73.0, 32.7, 74.5, 4.0)  # the drive's own black bezel, 146 x 41.8
LIP = 5.0  # the sloping frame about it
GROOVE = (-70.0, 70.0, 53.6, 59.6, 3.5)  # its mouth in the bezel: the slot is at its top, the lower lip slopes; how deep
SLOT = (-68.0, 68.0, 55.6, 59.2, 22.0)
DIMPLE = (19.0, 57.7, 9.2, 11.5, 3.3)  # the finger recess, a dish cut by the groove: x, z, half its width and height, depth
DRIVE_LED = (-57.0, 39.2, 2.2)  # x, z, radius
POD = (-74.0, -27.0, 1.0, 20.0)  # x0, x1, z0, z1
POD_D = (0.5, 18.0)
SWITCH = (-65.5, -47.0, 6.5, 16.5)  # its window; the knob is in the left of it
POWER_LED = (-37.0, 11.5, 2.6)
POWER_TEXT = (-70.0, -34.0, 23.6, 2.6)  # "OFF POWER ON": x0, x1, its middle, the capitals' height

# The lever: its pivot, and the arm from the pivot (open: to the right)
PIVOT = (-38.0, 68.8)
ARM = (32.5, 5.0, 6.0)  # length, half its width, how far it stands out of the inset
TAIL = 5.0  # what of it is on the other side of the pivot
GRIP = (-1.0, 32.5, 4.0, 5.0)  # the ridge's chart: from, to, half its width; how far the ridge stands on the arm
RIDGE = (-0.4, 4.0)  # the ridge on the arm's upper half, from the pivot's height
HUB = (4.2, 3.0)  # the pyramid on the pivot: half its side, height
SHUT = math.radians(90)  # about Blender's +Y

# The disk, as models/media/floppy525.glb: where its origin (the middle of its back) is
DISK, DISK_T = 133.35, 1.6
DISK_X = (SLOT[0] + SLOT[1]) / 2
DISK_Z = (SLOT[2] + SLOT[3]) / 2 - DISK_T / 2
DISK_IN = 8.0  # how far inside the face its last edge is when it is in
DISK_Y = (INSET[4] + 2.0 - DISK / 2, DISK_IN + DISK / 2)  # at the slot's mouth, and in the drive

# The band's print: "ATARI" from x0 and "1050" up to x1 from the left edge, where the one ends, its middle from the band's front, capitals
BAND_TEXT = (13.8, 63.3, 39.6, 10.2, 8.6)

# The back, seen from behind: x from its left edge
BACK_TEXT = (2.6, 32.0)  # the raised lettering: capitals' height, its middle
BACK_WORDS = ((23.3, 50.8), (77.8, 110.6), (140.0, 161.8))
BACK_BRACKET = (69.8, 117.8)
LOW_VENTS = (33.0, 6.0, 20, 2.6)  # the small slots along the bottom: first, pitch, how many, width
RECESS = (13.0, 174.0, 8.0, 36.5)
RECESS_IN = (9.0, 1.5, 7.0)  # its floor: how far in at the sides, above and below, and how deep
SELECT = (29.0, 43.6, 16.0, 26.0)
SIO = ((54.5, 86.7, 10.0, 25.0), (101.0, 133.2, 10.0, 25.0))
POWER_IN = (151.2, 17.5, 5.9)
BACK_VENTS = (13.0, 8.0, 21, 3.4, 47.0)  # first slot's x, pitch, how many, width, z0

# The slots along the top's long edges
VENTS = (46.5, 8.0, 32, 3.6)  # first slot's y, pitch, how many, width
VENT = (7.5, 11.0)  # how far a slot goes over the top from the side's face, and down the side
SIDE = (10.0, FOOT)  # on the sides the brown reaches back to the band's front at the top, and to here at the bottom

FEET = ((-70.0, 40.0), (70.0, 40.0), (-70.0, 289.0), (70.0, 289.0))
FOOT_R = 7.0
LABEL = (57.0, 131.0, 135.0, 185.0)  # on the underside, seen from below with the front nearest: x0, x1, y0, y1
LABEL_WELL = 7.0  # the moulded frame about it
UNDER_VENTS = (64.0, 8.0, 26, 3.6)  # the slots in the bottom's cut edges: first y, pitch, how many, width
SCREWS = ((18.0, 165.0, 2.6), (14.0, 62.0, 4.2), (26.0, 52.0, 2.6))  # holes: from the side's face, y, radius; on both sides

# mm per texel, before the atlas is made to fit
DENSITY = {"front": 0.055, "grip": 0.05, "back": 0.085, "top": 0.14, "side": 0.14, "under": 0.25, "flat": 2.0}
FLAT = (16.0, 16.0)
FLATS = ("black", "dark", "brown", "case", "rubber", "silver", "lever", "dimple", "vent", "knob", "led_power", "led_drive")
# chart: (the axes it is laid out along, their signs, where it starts)
CHARTS = {
    "front": ((0, 2), (1, 1), (-HW, 0.0), (W, H)),
    "back": ((0, 2), (-1, 1), (HW, 0.0), (W, H)),
    "top": ((0, 1), (1, 1), (-HW, 0.0), (W, D)),
    "under": ((0, 1), (-1, 1), (HW, 0.0), (W, D)),
    "left": ((1, 2), (-1, 1), (D, 0.0), (D, H)),
    "right": ((1, 2), (1, 1), (0.0, 0.0), (D, H)),
    "band": ((0, 1), (1, 1), (-HW, PANEL_D), (W, BAND_D - PANEL_D)),
    "grip": ((0, 2), (1, 1), (PIVOT[0] + GRIP[0] - 3.0, PIVOT[1] - GRIP[2]), (GRIP[1] - GRIP[0] + 3.0, 2 * GRIP[2])),
}
CLASS = {"left": "side", "right": "side", "band": "front"}


def brown_to(z):
    """How far back the front panel's brown goes on the sides."""
    return SIDE[0] + (PANEL_D - SIDE[0]) * min(1.0, max(0.0, (z - SIDE[1]) / (H - CHAMFER_TOP - SIDE[1])))


def faces():
    out = {k: (*c[3], CLASS.get(k, k)) for k, c in CHARTS.items()}
    for f in FLATS:
        out[f] = (*FLAT, "flat")
    return out


_cache = []


def pack():
    if not _cache:
        _cache.append(atlas.pack(faces(), DENSITY, ("flat",), SIZE))
    return _cache[0]


def spot(chart, p):
    """A point in mm to the chart's own two coordinates."""
    (i, j), (si, sj), (oi, oj), _ = CHARTS[chart]
    return (p[i] - oi) * si, (p[j] - oj) * sj


if __name__ == "__main__":
    rects, s = pack()
    print("scale %.3f" % s)
    for k, r in rects.items():
        print(k, r.size(), round(r.mpp, 3))
