"""Shared dimensions, in mm, and the texture atlas. X right, Y back (0 = the
bezel's face), Z up from the table. The front is -Y."""

import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
import atlas

SIZE = 4096  # the base colour; normals and occlusion are half of it
W, D, H = 155.4, 203.2, 69.85  # Commodore's sheet: 2.75 x 6.12 x 8 inches (H x W x D), 2 lbs
HW = W / 2
FOOT = 1.0  # the case's bottom
SEAM = 35.5  # where the shells meet (the rear photo)
STEP = 0.8  # the upper shell stands out over the lower
TOP_R, BOTTOM_R, REAR_R = 6.0, 3.0, 4.0  # rounded edges of the shells

# The bezel: a part of its own in front of the shells, with a gap behind it
BEZEL = 16.0
GAP = (1.0, 1.2)  # the gap's width, and how far in its floor is
FACE_R, FILLET = 5.0, 2.0  # the face's corners, and the rounding of its edge

# Sunk into the face: x0, x1, z0, z1, depth
COLUMN = (-23.25, 23.25, 18.35, 61.85, 4.0)  # the thumb channel, from over the slot down to the groove
COLUMN_CUT = 2.5  # its sides and its top slope in over this much, round at the upper corners
RECESS = (-48.25, 48.25, 42.35, 49.0, 2.5)  # the band the slot is in; its lower lip slopes
SLOT = (-46.5, 46.5, 44.6, 49.0, 116.0)
POCKET = (-12.75, 12.75, 34.85, 54.85, 7.5)  # the finger pocket in the channel
POCKET_OPEN = (42.6, 50.85)  # there the opening is taller
MOUTH = 9.5  # where the slot's own walls start
GROOVE = (-70.2, 70.2, 18.35, 20.35, 1.5)
LED = (56.8, 62.8, 18.35, 20.35, 2.5)  # its window in the groove
LED_FACE = 1.1  # how far in the lens is
BUTTON = (30.8, 47.3, 30.35, 36.35)
BUTTON_HOLE = (30.3, 47.8, 29.85, 36.85, 8.0)
BUTTON_OUT, BUTTON_IN, BUTTON_TRAVEL = 3.5, 4.5, 2.5
BADGE = (-69.7, -57.5, 49.85, 61.85)

# The disk, as models/media/floppy35.glb: its origin is the middle of its underside
DISK_W, DISK_L, DISK_T = 90.0, 94.0, 3.3
DISK_X = 0.0
DISK_Z = (SLOT[2] + SLOT[3]) / 2 - DISK_T / 2
DISK_IN = 8.0  # how much of it is inside the face at the slot's mouth
DISK_Y = (DISK_IN - DISK_L / 2, MOUTH + 6.0 + DISK_L / 2)

# The back, in these axes (seen from behind, +x is on the left)
VENTS = (-41.25, 6.42, 14, 2.2)  # first slot's x, pitch, how many, width
VENT = (8.0, 5.5)  # how far a slot goes over the top, and down the back
PORT = (3.2, 53.7, 12.0, 25.0, 3.0)  # the 23-pin socket's opening
GROMMET = (-33.3, -18.3, 20.3, 36.8, 3.0)  # x0, x1, z0, z1, how far it stands out
CABLE = (-25.8, 26.8, 4.5, 22.0)  # x, z, radius, the stub's length

# The underside
FEET = ((-46.7, 33.2), (46.7, 33.2), (-46.7, 174.2), (46.7, 174.2))
FOOT_SIZE = (19.0, 3.0)  # its side, and the cut of its corners
SCREWS = ((64.1, 45.5), (64.1, 183.7))  # on both sides
SCREW_R = 4.5
UNDER_VENTS = (33.7, 6.7, 11, 2.0, 13.6)  # y of their middle, pitch, how many, width, length
LABEL = (-30.0, 30.0, 71.0, 153.0)  # x0, x1, y0, y1

# mm per texel, before the atlas is made to fit
DENSITY = {"front": 0.045, "back": 0.07, "top": 0.1, "side": 0.1, "under": 0.1, "flat": 2.0}
FLAT = (16.0, 16.0)
FLATS = ("case", "wall", "dark", "vent", "foot", "button", "grommet", "cable", "led_drive")
# chart: (the axes it is laid out along, their signs, where it starts, its size)
CHARTS = {
    "front": ((0, 2), (1, 1), (-HW, 0.0), (W, H)),
    "back": ((0, 2), (-1, 1), (HW, 0.0), (W, H)),
    "top": ((0, 1), (1, 1), (-HW, 0.0), (W, D)),
    "under": ((0, 1), (-1, 1), (HW, 0.0), (W, D)),
    "left": ((1, 2), (-1, 1), (D, 0.0), (D, H)),
    "right": ((1, 2), (1, 1), (0.0, 0.0), (D, H)),
}
CLASS = {"left": "side", "right": "side"}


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
