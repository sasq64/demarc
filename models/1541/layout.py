"""Shared dimensions, in mm, and the texture atlas. X right, Y back (0 = the
case's front), Z up from the table. The front is -Y."""

import math
import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
import atlas

SIZE = 4096  # the base colour; normals and occlusion are half of it
W, D, H = 200.0, 374.0, 97.0
HW = W / 2
FOOT = 3.0  # the case's bottom
SEAM = 42.0  # where the shells meet
STEP = 1.2  # the upper shell stands out over the lower
DRAFT = (2.5, 2.0)  # how much narrower each side is at the top, and at the bottom
ROUND_TOP, ROUND_BOTTOM = 8.0, 5.0  # the long edges
# The ends' edges: how deep the rounding is, and how far it takes the sides, the top and the bottom in
FRONT = (7.0, 5.0, 8.0, 3.0)
BACK = (5.0, 4.0, 5.0, 3.0)

# The front
BADGE = (-94.5, 94.5, 67.0, 88.0)
BADGE_R = 2.2
RAINBOW = (-21.4, 25.0, 84.4, 3.45, 2.1)  # x0, x1, the top stripe's middle, pitch, thickness
MARK = (-84.5, 77.5, 10.0)  # the C= mark: its middle, height
WORD = (-77.4, -28.3, 75.6, 3.9, 1.25)  # "commodore": x0, x1, baseline, x-height, stroke
MODEL = (55.3, 77.4, 74.1, 6.3, 1.6)  # "1541"
POWER_LED = (-87.1, 24.1, 2.8, 4.4)  # x, z, the lens, its ring

# The drive's bezel
BEZEL = (-76.0, 80.0, 11.5, 62.5)
BEZEL_OUT = 3.5
CHANNEL = (-70.7, 77.0, 39.0, 47.0, 2.0)  # x0, x1, z0, z1, depth
SLOT = (-69.0, 75.5, 41.4, 45.0, 16.0)
ARROW = (72.0, 76.5, 39.6, 46.4)  # the grey triangle at the slot's end
POCKETS = (  # recesses, later ones over earlier ones
    (-47.0, 0.0, 47.0, 59.0, 2.5),  # where the lever lies when open
    (0.0, 40.0, 47.0, 59.0, 1.2),
    (-48.5, -41.0, 14.4, 39.0, 1.0),  # the strip with the drive's light
    (-41.0, -5.0, 14.4, 39.0, 2.5),  # where the lever lies when shut
    (-5.0, 40.0, 14.4, 39.0, 8.0),  # for the fingers
)
DRIVE_LED = (-47.9, -42.1, 17.3, 19.2)

# The lever: its pivot, the hub, and the arm from the pivot
PIVOT = (-30.4, 55.9)
HUB_R, HUB_OUT = 8.0, 13.0  # how far the hub stands out of the bezel
ARM = (30.5, 3.4, 4.5)  # length, half its width, how far it stands out of the bezel
SHUT = math.radians(90)  # about Blender's +Y

# The disk, as models/media/floppy525.glb: where its origin (the middle of its back) is
DISK, DISK_T = 133.35, 1.6
DISK_X = (SLOT[0] + SLOT[1]) / 2
DISK_Z = (SLOT[2] + SLOT[3]) / 2 - DISK_T / 2
DISK_IN = 8.0  # how far inside the bezel its last edge is when it is in
DISK_Y = (-BEZEL_OUT + 2.0 - DISK / 2, -BEZEL_OUT + DISK_IN + DISK / 2)  # at the slot's mouth, and in the drive

# The back, seen from behind: x from its left edge
SWITCH = (31.4, 47.9, 19.4, 55.0, 2.5)  # x0, x1, z0, z1, how far out
BLOCK = (53.6, 111.4, 14.4, 48.0, 7.0)
INLET = (68.3, 97.1, 20.4, 42.7)
FUSE = (130.7, 37.3, 9.5, 11.0)  # x, z, radius, how far out
DIN = ((128.3, 78.0), (148.3, 77.3))
DIN_R = 8.4
LABELS = dict(fcc=(3.6, 56.9, 57.0, 79.0), serial=(62.4, 112.6, 50.1, 91.5), warning=(145.0, 195.3, 39.4, 61.6), made=(145.4, 195.3, 14.4, 36.6))

# The top
VENTS = (239.0, 4.8, 27, 2.0, 79.0)  # the first groove's y, pitch, how many, width, how far down the sides
EMBLEM = (0.0, 207.0, 32.0, 24.0)

FEET = ((-78.0, 30.0), (78.0, 30.0), (-78.0, 344.0), (78.0, 344.0))
FOOT_R = 9.0

# mm per texel, before the atlas is made to fit
DENSITY = {"front": 0.075, "bezel": 0.06, "back": 0.1, "top": 0.16, "side": 0.16, "under": 0.3, "flat": 2.0}
FLAT = (16.0, 16.0)
FLATS = ("black", "gloss", "dark", "case", "rubber", "led_power", "led_drive")
# chart: (the axes it is laid out along, their signs, where it starts)
CHARTS = {
    "front": ((0, 2), (1, 1), (-HW, 0.0), (W, H)),
    "back": ((0, 2), (-1, 1), (HW, 0.0), (W, H)),
    "top": ((0, 1), (1, 1), (-HW, 0.0), (W, D)),
    "under": ((0, 1), (-1, 1), (HW, 0.0), (W, D)),
    "left": ((1, 2), (-1, 1), (D, 0.0), (D, H)),
    "right": ((1, 2), (1, 1), (0.0, 0.0), (D, H)),
    "bezel": ((0, 2), (1, 1), (BEZEL[0], BEZEL[2]), (BEZEL[1] - BEZEL[0], BEZEL[3] - BEZEL[2])),
    # What stands out of the back, each seen from behind
    "switch": ((0, 2), (-1, 1), (HW - SWITCH[0], SWITCH[2]), (SWITCH[1] - SWITCH[0], SWITCH[3] - SWITCH[2])),
    "block": ((0, 2), (-1, 1), (HW - BLOCK[0], BLOCK[2]), (BLOCK[1] - BLOCK[0], BLOCK[3] - BLOCK[2])),
    "fuse": ((0, 2), (-1, 1), (HW - FUSE[0] + FUSE[2], FUSE[1] - FUSE[2]), (2 * FUSE[2], 2 * FUSE[2])),
}
CLASS = {"left": "side", "right": "side", "switch": "back", "block": "back", "fuse": "back"}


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


def half_width(z):
    if z >= SEAM:
        return HW - DRAFT[0] * (z - SEAM) / (H - SEAM)
    return HW - STEP - DRAFT[1] * (SEAM - z) / (SEAM - FOOT)


if __name__ == "__main__":
    rects, s = pack()
    print("scale %.3f" % s)
    for k, r in rects.items():
        print(k, r.size(), round(r.mpp, 3))
