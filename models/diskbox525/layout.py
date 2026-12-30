"""Sizes in mm of the 5.25" disk box, where its disks stand, and the texture atlas. X right, Y back (0 = the
front, where the lock is), Z up from the table. The model's origin is on the table under the middle: (0, D / 2, 0)."""

import math
import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
import atlas

SIZE = 2048  # the base colour; normals and occlusion are half of it
W, D, H = 156.0, 345.0, 142.0
HW = W / 2
FOOT = 3.0  # the tray's bottom over the table
FLOOR = 6.0  # the floor inside
WALL = 2.5
INSET = 3.0  # the tray's upper wall stands inside the lid
BELT = 28.0  # where the tray is widest
TAPER, CHIN, HEEL = 4.0, 14.0, 8.0  # how far in the bottom is at the sides, the front and the back
ROUND = 6.0  # the upright corners
# Lines along the sides, (y, z): where the lid rests, and the tray's rim inside it
HULL_IN = 1.5  # the tray's sides are this far inside the lid's, whose ears hang over them
SHOULDER = ((0.0, 40.0), (30.0, 40.0), (D - 40, 58.0), (D, 58.0))
RIM = ((0.0, 45.0), (135.0, 54.0), (205.0, 101.0), (D, 107.0))  # low at the front, a step up to the tall back
STATIONS = (30.0, 135.0, 205.0, D - 40)  # where the rings have points along the sides
LEAN = math.radians(15)  # the disks, and the back wall inside they rest on
BACK_IN = D - 9.8  # the inner back wall at the rim: the disks' tops lean on past it, and stay inside the lid
REST = BACK_IN - (RIM[-1][1] - FLOOR) * math.tan(LEAN)  # and at the floor
FRONT_IN = CHIN + 5.0  # the inner front wall at the floor
RIBS = (8, 30.0)  # ridges across the floor: how many between the walls, and the slots' length at each side

# The lid: its front edge, the slope with the lock, the flat top
GAP = 0.4  # between the lid and the shoulder
LIP = 46.0  # the upright front edge ends here
TOP_Y = 60.0  # the slope ends here
LID_ROUND = 5.0  # between the sides and the top
EAR = 12.0  # the lid's sides hang down over the tray as round ears about the hinge
HINGE = (D - EAR, 46.0)  # the hinge's axis, low at the back: y, z
BACK_FROM = HINGE[1] + 16.0  # the lid's back wall starts here, and so swings clear of the tray's; below it the tray's own shows
OPEN = math.radians(100)  # the lid's turn about -X (Blender), top to the back
PADS = ((-52.0, 82.0), (52.0, 82.0), (-52.0, D - 34), (52.0, D - 34), 13.0, 10.0, 1.2)  # for stacking, on the top: places, size, height
PIN = (4.0, 1.5)  # the hinge pins: radius, how far out of the lid
GRIP = (-32.0, 32.0, 7.0)  # the finger grip under the lid's front: x0, x1, how far out
LID_COLOR = (0.09, 0.06, 0.035, 0.5)  # smoke, linear, with alpha

# The lock, on the slope: how far up the slope its middle is, bezel radius, plug radius, out, in
LOCK = (14.0, 9.5, 6.5, 4.0, 13.0)
LABEL = (80.0, 40.0, 24.0)  # the paper label on the slope: width, height along it, lower edge from the lock's middle
LIFT = 0.1  # the label over the lid
CATCH = (-15.0, 15.0, 30.0, 39.5, 3.5)  # on the tray's front: x0, x1, z0, z1, how far out
FEET = ((-58.0, 34.0), (58.0, 34.0), (-58.0, D - 28), (58.0, D - 28))
FOOT_R = 6.0

# The disks, as models/media/floppy525.glb: its origin is the middle of its back, its Y up the label, its Z out of the front
DISK, DISK_T = 133.35, 1.6
CAPACITY = 100
K = 12  # triangles of each stand-in disk: 2 lower front, 2 upper front, 2 top, 2 left, 2 right, 2 back
FACE_SPLIT = 30.0  # the upper front is this much of the face, from the top
DISK_Z = FLOOR + 0.3 + DISK / 2 * math.cos(LEAN)
DISK_Y = (REST + (DISK_Z - FLOOR) * math.tan(LEAN) - 1.0 / math.cos(LEAN), 46.0)  # disk 0 at the back, and the last
VARIANTS = 4  # painted faces
DISK_TURN = math.pi / 2 - LEAN  # about +X (Blender, and glTF)


def along(line, y):
    for (y0, z0), (y1, z1) in zip(line, line[1:]):
        if y <= y1:
            return z0 + (z1 - z0) * (max(y, y0) - y0) / (y1 - y0)
    return line[-1][1]


def lid_top(y):
    """The lid's highest line: the lip's top, the slope, the flat."""
    return LIP + (H - LIP) * min(1.0, max(0.0, y / TOP_Y))


def lid_bottom(y):
    """The lid's sides' lower edge."""
    if y < HINGE[0] - EAR - 1e-6:
        return along(SHOULDER, y) + GAP
    return HINGE[1] - math.sqrt(max(0.0, EAR ** 2 - (y - HINGE[0]) ** 2))


def disk_origin(i):
    """Where floppy525.glb's root goes for disk i, in this file's mm."""
    return (0.0, DISK_Y[0] + (DISK_Y[1] - DISK_Y[0]) * i / (CAPACITY - 1), DISK_Z)


def disk_point(i, x, y, z):
    """A point of disk i, given in the floppy's own axes, in this file's mm."""
    o = disk_origin(i)
    s, c = math.sin(LEAN), math.cos(LEAN)
    return (o[0] + x, o[1] + y * s - z * c, o[2] + y * c + z * s)


def variant(i):
    return (i * 7 + i // 3) % VARIANTS


def lock_frame():
    """The lock's middle on the slope, the way out of it, and the way up the slope."""
    dy, dz = TOP_Y, H - LIP
    n = math.hypot(dy, dz)
    up = (0.0, dy / n, dz / n)
    out = (0.0, -dz / n, dy / n)
    return (0.0, up[1] * LOCK[0], LIP + up[2] * LOCK[0]), out, up


def label_corners():
    """Lower left, lower right, upper right, upper left, seen from the front."""
    w, h, low = LABEL
    c, out, up = lock_frame()
    at = lambda x, s: tuple(c[k] + (x, 0, 0)[k] + up[k] * s + out[k] * LIFT for k in range(3))
    return [at(-w / 2, low), at(w / 2, low), at(w / 2, low + h), at(-w / 2, low + h)]


# mm per texel, before the atlas is made to fit
DENSITY = {"disk": 0.26, "lock": 0.08, "side": 0.36, "top": 0.36, "in": 0.45, "under": 0.8, "flat": 2.0}
FLAT = (16.0, 16.0)
FLATS = ("plastic", "chrome", "pin", "foot", "jacket")
ZMAX = 110.0
# chart: (the axes it is laid out along, their signs, where it starts, its size)
CHARTS = {
    "front": ((0, 2), (1, 1), (-HW, 0.0), (W, ZMAX)),
    "back": ((0, 2), (-1, 1), (HW, 0.0), (W, ZMAX)),
    "left": ((1, 2), (-1, 1), (D, 0.0), (D, ZMAX)),
    "right": ((1, 2), (1, 1), (0.0, 0.0), (D, ZMAX)),
    "top": ((0, 1), (1, 1), (-HW, 0.0), (W, D)),
    "under": ((0, 1), (-1, 1), (HW, 0.0), (W, D)),
    "floor": ((0, 1), (1, 1), (-HW, 0.0), (W, D)),
    "in_front": ((0, 2), (-1, 1), (HW, 0.0), (W, ZMAX)),
    "in_back": ((0, 2), (1, 1), (-HW, 0.0), (W, ZMAX)),
    "in_left": ((1, 2), (1, 1), (0.0, 0.0), (D, ZMAX)),
    "in_right": ((1, 2), (-1, 1), (D, 0.0), (D, ZMAX)),
    "lock": ((0, 1), (1, 1), (-LOCK[1] - 1, -LOCK[1] - 1), (2 * LOCK[1] + 2, 2 * LOCK[1] + 2)),  # in the lock's own plane
}
for _v in range(VARIANTS):
    CHARTS["disk%d" % _v] = ((0, 1), (1, 1), (-DISK / 2, -DISK / 2), (DISK, DISK))  # in the floppy's own axes
CLASS = {"front": "side", "back": "side", "left": "side", "right": "side", "floor": "in", "in_front": "in", "in_back": "in", "in_left": "in",
         "in_right": "in", **{"disk%d" % v: "disk" for v in range(VARIANTS)}}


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
    print("disk 0", disk_origin(0), "last", disk_origin(CAPACITY - 1), "pitch", (DISK_Y[0] - DISK_Y[1]) / (CAPACITY - 1))
