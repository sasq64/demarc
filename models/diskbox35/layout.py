"""Shared dimensions, in mm, and the texture atlas. X right, Y back, Z up from the table; the origin is on the
table under the middle of the box. The front (low, with the lock) is -Y, the hinge is at the back."""

import math
import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
import atlas

SIZE = 2048  # the base colour; normals and occlusion are half of it
W, D, H = 106.0, 196.0, 112.0
HW, HD = W / 2, D / 2
FOOT = 1.5  # the tray's underside
FLOOR = 4.0  # what the disks stand on
WALL = 3.0  # outer face to inner face
LEDGE, LIP = 1.7, 3.0  # the step the lid sits on, and how far the tray's inner lip stands over it
RIM_FRONT, RIM_BACK = 30.0, 60.0  # where tray and lid meet, at the front and at the back
RIM_Y = (-60.0, 30.0)  # level before the first and behind the second, a slope between
GAP = 0.4  # between the lid's edge and the ledge
FLARE = 6.0  # the tray's front leans out by this from the table to the rim
KINK = RIM_FRONT + 8.0  # the lid's front is upright to here, the lip with the grip
TOP_Y = -62.0  # and slopes back from there to the flat top, which begins here
ROUND, CORNER_SEG = 8.0, 4  # the upright edges
LID_EDGE = ((5.0, 0.0), (1.5, 1.5), (0.0, 5.0))  # the lid's top edge: how far under the top, how far in

# The hinge: round pins on the tray's sides, low at the back, which the lid's ears reach down to
AXIS = (HD - 4.0, 30.0)  # y, z
EAR_R, EAR_OUT, EAR_FROM, EAR_UP = 7.0, 0.8, 66.0, 2.0  # round the pin, outside the wall, from this y, over the lid's edge
PIN_R, PIN_OUT = 4.5, 3.2  # the pin's head, and how far it stands out of the wall
SMOKE = (0.09, 0.06, 0.035, 0.5)  # the lid: linear colour and alpha
OPEN = math.radians(100)  # the lid turns back by this, about -X: a bit past upright

# The lock, in the lid's front; and the grip under it
LOCK_Z = RIM_FRONT + 26.0
LOCK_R, LOCK_OUT = 7.0, 3.0
CAM = (3.0, 6.0, 10.0, -1.0)  # half its width, how far in, from and to under the lock's middle
LABEL = (80.0, 40.0, 12.0)  # the paper label on the lid's slope: width, height along the slope, lower edge from the lock's middle
LIFT = 0.1  # the label over the lid
GRIP = (22.0, 2.5, 7.0, 5.0)  # half its width, from and to above the rim, how far out
FLANGE = (40.0, 4.0, 5.0)  # the ledge across the tray's front, under the grip: half its width, height, how far out
CATCH = (7.0, 1.0, 4.0)  # the slot in the ledge that the cam goes into: half its width, from and to in front of the wall

FEET = ((-41.0, -74.0), (41.0, -74.0), (-41.0, 84.0), (41.0, 84.0))
FOOT_HALF = 6.0

# The disks: models/media/floppy35.glb, whose origin is the middle of its back and whose label looks along its +Z
DISK = (90.0, 94.0, 3.3)
CAPACITY = 40
K = 10  # triangles of each stand-in disk: front, top, left, right, back
TILT = math.radians(12)  # they lean back
PITCH = 4.0
VARIANTS = 5  # painted fronts and edges, as PLASTICS in crates/minimarc/src/player/vr/made.rs
PLASTICS = ((40, 70, 150), (120, 120, 125), (25, 25, 28), (170, 35, 35), (205, 170, 40))
SHELL_GREY = 0.8  # media's Shell, which the plastic's colour is multiplied by


def variant(i):
    return (i * 3 + i // 5) % VARIANTS


def rim(y):
    t = min(max((y - RIM_Y[0]) / (RIM_Y[1] - RIM_Y[0]), 0.0), 1.0)
    return RIM_FRONT + t * (RIM_BACK - RIM_FRONT)


def front_y(z):
    if z <= RIM_FRONT:
        return -HD + FLARE * (1 - z / RIM_FRONT)
    return -HD + (TOP_Y + HD) * max(z - KINK, 0.0) / (H - KINK)


def ring(z, inset=0.0):
    """The box's outline at a height, taken in by `inset`: (x, y) from the front's middle, counter-clockwise from above."""
    r = max(ROUND - inset, 1.0)
    x1, y0, y1 = HW - inset, front_y(z) + inset, HD - inset
    out = [(0.0, y0), (x1 / 2, y0)]
    for cx, cy, a0, extra in ((x1 - r, y0 + r, -90, (x1, RIM_Y[0], x1, -15.0, x1, RIM_Y[1])), (x1 - r, y1 - r, 0, (x1 / 2, y1, 0.0, y1, -x1 / 2, y1)),
                              (-x1 + r, y1 - r, 90, (-x1, RIM_Y[1], -x1, -15.0, -x1, RIM_Y[0])), (-x1 + r, y0 + r, 180, (-x1 / 2, y0))):
        for i in range(CORNER_SEG + 1):
            a = math.radians(a0 + 90 * i / CORNER_SEG)
            out.append((cx + r * math.cos(a), cy + r * math.sin(a)))
        out += list(zip(extra[::2], extra[1::2]))
    return out


def ring_on_rim(inset=0.0, up=0.0):
    """The outline where it meets the rim's plane, raised by `up`: (x, y, z)."""
    zs = [RIM_FRONT] * len(ring(0))
    for _ in range(8):
        zs = [rim(ring(z, inset)[k][1]) + up for k, z in enumerate(zs)]
    return [(*ring(z, inset)[k], z) for k, z in enumerate(zs)]


# A disk's own axes in the box: across (its +X is our -X), up its label (+Y is down, the shutter's end), and
# through it (+Z is the front, tipped up as the disk leans back)
DISK_X = (-1.0, 0.0, 0.0)
DISK_Y = (0.0, -math.sin(TILT), -math.cos(TILT))
DISK_Z = (0.0, -math.cos(TILT), math.sin(TILT))
SLOT_Z = FLOOR + 0.4 + (DISK[1] / 2 + 0.15) * math.cos(TILT) + 0.15 * math.sin(TILT)
SLOT_Y0 = HD - WALL - 0.8 - DISK[1] / 2 * math.sin(TILT)


def slot(i):
    """Where floppy35.glb's root goes for disk i; 0 is the backmost."""
    return (0.0, SLOT_Y0 - PITCH * i, SLOT_Z)


def disk_point(i, x, y, z):
    """A point in a disk's own mm to the box's."""
    o = slot(i)
    return tuple(o[k] + x * DISK_X[k] + y * DISK_Y[k] + z * DISK_Z[k] for k in range(3))


def lid_front_normal():
    n = (0.0, -(H - KINK), TOP_Y + HD)
    l = math.hypot(*n)
    return tuple(v / l for v in n)


def label_corners():
    """Lower left, lower right, upper right, upper left, seen from the front."""
    w, h, up = LABEL
    n = lid_front_normal()
    at = lambda x, s: (x, front_y(LOCK_Z) + s * n[2] + LIFT * n[1], LOCK_Z - s * n[1] + LIFT * n[2])
    return [at(-w / 2, up), at(w / 2, up), at(w / 2, up + h), at(-w / 2, up + h)]


# mm per texel, before the atlas is made to fit
DENSITY = {"wall": 0.14, "floor": 0.16, "under": 0.3, "rim": 0.3, "disk": 0.2, "lock": 0.04, "flat": 2.0}
FLAT = (16.0, 16.0)
FLATS = ("plastic", "smoke", "metal", "dark") + tuple(f"edge{v}" for v in range(VARIANTS))
ZB = RIM_BACK + LIP + 1.0
# chart: (the axes it is laid out along, their signs, where it starts, its size, class)
CHARTS = {
    "out_front": ((0, 2), (1, 1), (-HW, 0.0), (W, RIM_FRONT + LIP + 8.0), "wall"),
    "out_back": ((0, 2), (-1, 1), (HW, 0.0), (W, ZB), "wall"),
    "out_left": ((1, 2), (-1, 1), (HD, 0.0), (D, ZB), "wall"),
    "out_right": ((1, 2), (1, 1), (-HD, 0.0), (D, ZB), "wall"),
    "in_front": ((0, 2), (-1, 1), (HW, 0.0), (W, RIM_FRONT + LIP + 8.0), "wall"),
    "in_back": ((0, 2), (1, 1), (-HW, 0.0), (W, ZB), "wall"),
    "in_left": ((1, 2), (1, 1), (-HD, 0.0), (D, ZB), "wall"),
    "in_right": ((1, 2), (-1, 1), (HD, 0.0), (D, ZB), "wall"),
    "floor": ((0, 1), (1, 1), (-HW, -HD), (W, D), "floor"),
    "under": ((0, 1), (-1, 1), (HW, -HD), (W, D), "under"),
    "rim": ((0, 1), (1, 1), (-HW, -HD), (W, D), "rim"),
}
LOCK_CHART = 2 * LOCK_R + 2.0


def faces():
    out = {k: (*c[3], c[4]) for k, c in CHARTS.items()}
    out["lock"] = (LOCK_CHART, LOCK_CHART, "lock")
    for v in range(VARIANTS):
        out[f"disk{v}"] = (DISK[0], DISK[1], "disk")
    out["disk_back"] = (DISK[0], DISK[1], "disk")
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
    (i, j), (si, sj), (oi, oj), _, _ = CHARTS[chart]
    return (p[i] - oi) * si, (p[j] - oj) * sj


if __name__ == "__main__":
    rects, s = pack()
    print("scale %.3f" % s)
    for k, r in rects.items():
        print(k, r.size(), round(r.mpp, 3))
    print("slots", slot(0), slot(CAPACITY - 1), "top", disk_point(0, 0, -47, 3.45)[2])
