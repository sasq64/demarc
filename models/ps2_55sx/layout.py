"""Sizes of the IBM PS/2 Model 55 SX (8555), mm. x to the right seen from the front, y from the bezel's face to the
back, z up from the table."""

import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
import atlas

SIZE = 4096
W, D, H = 406.0, 397.0, 102.0  # published; the depth with the bezel, the height with the feet
HW = W / 2

# The steel cover: top and both sides
BEZEL_D = 16.0  # the plastic front, from the side photo
COVER_HW = 201.5
COVER_TOP = 101.0
COVER_LOW = 20.0
COVER_R = 3.0
COVER_T = 1.2
REAR_IN = 5.0  # the rear panel stands this far inside the cover's end
BASE = (-199.5, 199.5, 8.0, D - REAR_IN - 0.5, 5.0, COVER_LOW + 1)  # the chassis under the cover
FOOT_H, FOOT_R = 5.0, 12.0
FEET = ((-165.0, 45.0), (165.0, 45.0), (-165.0, 350.0), (165.0, 350.0))

# The bezel
BEZEL_Z = (12.0, H)
BEZEL_R = 4.0  # its corners, seen from the front
BEZEL_EDGE = 2.5  # the rounding of its front edge
FIELD = (-199.5, 199.5, 15.0, 99.0)  # the part of the face that is built of cells
ROW = (41.0, 62.5, 97.0)  # the lower band's top, the recessed row's top, the panels' top
TRAY = 6.0  # how deep the recessed row and the gaps round the panels are
PANEL_OUT = 0.8  # the panels' faces, behind the frame's
PANEL_X = (-199.0, -75.0, 33.5, 144.3, 199.0)  # badge, floppy, blank, switch
GAP = 1.0
BLANK_LOW = 68.0  # the blank panel ends higher, over the vents
TAB = (113.3, 143.8, 63.0, 68.5)  # but for its right end

# The floppy drive
DRIVE_X = (PANEL_X[1] + PANEL_X[2]) / 2
SLOT = (DRIVE_X - 46.5, DRIVE_X + 46.5, 75.6, 80.2, 112.0)  # x0, x1, z0, z1, depth
FINGER = (DRIVE_X - 18.0, DRIVE_X + 18.0, ROW[1] + 0.5, 90.5, PANEL_OUT + 4.0)
BUTTON = (3.3, 14.3, 65.3, 71.7)  # its hole
BUTTON_HOLE = 12.0
BUTTON_GAP = 0.25
BUTTON_LEN = 8.0
BUTTON_OUT = 0.0  # y of its face
BUTTON_TRAVEL = 3.0
LED_DISK = (-59.3, -53.8, 67.6, 70.2)
DISK_W, DISK_L, DISK_T = 90.0, 94.0, 3.3
DISK_X, DISK_Z = DRIVE_X, 76.25
DISK_Y = (-DISK_L / 2 + 8.0, DISK_L / 2 + 8.0)  # the disk's middle: at the mouth, and in

# Lights, vents and badge
LED_POWER = (121.5, 127.5, 57.0, 59.8)
HDD_DOT = (140.3, 65.3, 0.9)
VENTS = (37.5, 106.5, 44.0, 63.0, 14, 2.2)  # x0, x1, z0, z1, how many, width
BADGE = (-173.5, 80.5, 15.5, 12.0, 14.0)  # x, z, half width, half height, the lettering's turn in degrees
TYPE_LABEL = (150.0, 190.0, 15.5, 19.5)

# The power switch: a white lever in a pocket, on its pivot
SWITCH_POCKET = (163.0, 179.4, ROW[1] + 0.5, 94.5, 11.0)
SWITCH_PIVOT = (171.2, 7.0, 76.0)
SWITCH_W, SWITCH_LEN, SWITCH_T = 14.4, 10.5, 5.0
SWITCH_ON = 22.0  # degrees up; off is as far down
MARKS = (189.5, 77.5, 67.0)  # x, z of "|" and of "O"

# The rear panel, seen from behind: x from its left edge
REAR_Y = D - REAR_IN
REAR_Z = (9.0, 99.5)
REAR_FIELD = (3.5, 402.5, 6.0, 98.5)
VOLT = (34.0, 67.0, 77.0, 94.0, 6.0)
INLET = (37.0, 71.0, 46.0, 67.0, 14.0)
FAN = (121.0, 50.0, 36.0, 9.0)  # x, z, radius, depth
FAN_HUB = 14.0
FAN_RINGS = (20.0, 26.5, 33.0)
PLATE = (177.0, 373.0, 12.0, 34.0, 8.0)  # the bare plate with the ports, in its recess
SLOTS = (271.0, 362.0, 37.0, 94.0, 7.0)  # three card slots
SLOT_N = 3
KBD = (180.0, 219.0, 44.5, 58.0, 3.0)
REAR_LABEL = (180.0, 264.0, 66.0, 93.0)
PS2 = ((197.0, 23.0), (215.5, 23.0))
PS2_R = 6.8
DSUB = dict(parallel=(257.0, 23.0, 19.5), serial=(311.5, 23.0, 19.5), vga=(357.0, 23.0, 8.5))  # x, z, half the D's width
DSUB_H, DSUB_OUT, FLANGE = 4.4, 6.0, 6.5
REAR_LOGO = (40.5, 25.0, 12.5, 7.0)

# The left side's vents (seen from the front: the badge's side), three rows in three groups
SIDE_VENTS = dict(y=((60.0, 150.0), (163.0, 255.0), (268.0, 362.0)), z=((27.0, 43.0), (47.0, 63.0), (67.0, 83.0)), pitch=5.0, width=2.0)
LOCK = (40.0, 26.0, 5.0)  # y, z, radius: the cover lock on the left side

# mm per texel, before the atlas is made to fit
DENSITY = {"front": 0.1, "back": 0.11, "top": 0.2, "side": 0.19, "under": 0.4, "flat": 2.0}
FLAT = (16.0, 16.0)
FLATS = ("black", "dark", "rubber", "plastic", "grey", "white", "blue", "metal", "led_power", "led_disk")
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


def panels():
    """The four panels' boxes: x0, x1, z0, z1."""
    return [(PANEL_X[i] + GAP / 2, PANEL_X[i + 1] - GAP / 2, BLANK_LOW if i == 2 else ROW[1] + GAP / 2, ROW[2] - GAP / 2) for i in range(4)]


if __name__ == "__main__":
    rects, s = pack()
    print("scale %.3f" % s)
    for k, r in rects.items():
        print(k, r.size(), round(r.mpp, 3))
