"""Shared dimensions, in mm, and the texture atlas. X right, Y back, Z up from the table; the origin is on the table
under the middle of the body. The keys' end is -Y."""

import math
import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
import atlas

SIZE = 2048
W, D, H = 140.0, 251.0, 52.0  # the body; the handle's bar stands 9 mm out of the front
HW, YF, YR = W / 2, -D / 2, D / 2
FOOT = 2.5
DECK = 49.5  # the top of the upper shell
SEAM = 31.0
R_PLAN = 10.0  # the corners seen from above
EDGE = 4.0  # the top's edge, a soft bevel
# The top's height along y: flat, then the name strip and the keys slope to the front
SLOPE = ((-80.5, DECK), (-102.5, DECK - 3.5), (YF, DECK - 9.0))
# The underside rises to the front from here to there
CHAMFER = (-98.0, FOOT, YF, 21.0)

GRILLE = (-62.5, 62.5, 8.5, 120.0, 1.5, 4.5)  # x0, x1, y0, y1, how far it stands up, corner
SLATS = 27
SPEAKER = (-15.0, 55.0, 35.0)  # x, y, radius of the holes behind the slats
COUNTER = (-26.0, 27.0, -3.1, 5.9)
DIGITS = (2.0, 12.0, -0.8, 3.8)
RESET = (20.2, 1.6, 4.0, 6.4)  # x, y, width, depth
BADGE = (33.6, 59.4, 0.9, 6.5)
STRIP = (-59.0, 60.0, -101.3, -84.3)
LABELS = (-36.3, -18.8, -1.6, 16.0, 32.8, 49.6)  # the keys' names on it: x
MIC = (-65.5, -53.5, -116.5, -104.0)

# The door: its hinge is its rear lower edge
LID = (-67.5, 67.5, -82.5, -4.0, 2.5, 9.0)
LID_BEVEL = 1.2  # x0, x1, y0, y1, thickness, corner
HINGE = (LID[3], DECK)  # y, z
LID_OPEN = math.radians(-35)  # about +X
RIM = (-58.5, 58.5, -76.5, -11.5)  # the raised rim in the door
FIELD = (-50.0, 50.0, -64.0, -16.0)  # the dark field in it, ribbed at both ends
WINDOW = (-34.0, 34.0, -64.0, -16.0)  # the clear pane
WINDOW_R = 2.5
ARROW = ((-16.0, -60.6), (-16.0, -55.4), (14.5, -58.0))  # printed on the pane
RAIL = (52.0, 53.5, -71.0, -13.0, 34.0, 35.0, 49.0)  # the holder's brackets: x0, x1, y0, y1, the lip's z0, z1, how far in the lip reaches
BRACKETS = ((-71.0, -59.0), (-26.0, -13.0))  # each bracket's y0, y1
WELL = (-56.0, 56.0, -75.5, -7.5, 31.0)  # x0, x1, y0, y1, the floor

# The cassette, as models/media/cassette.glb: its origin is the middle of its back
TAPE = (100.4, 63.8, 12.0)
TAPE_AT = (0.0, -40.0, 35.0)
TAPE_OUT = 75.0  # how far it slides out of the open door, along the door

KEYS = ("Rec", "Play", "Rew", "FF", "Stop", "Pause")
KEY_X0, KEY_PITCH, KEY_W = -48.7, 17.5, 16.0
KEY_Y = (-123.0, -101.8)
KEY_UP = 1.5  # over the body's top
KEY_PIVOT_Z = 44.0
KEY_FRONT_Z = 35.0  # the front face's lower edge
LEDGE = 29.5  # the body's front under the keys
KEY_PRESS = math.radians(12)  # about +X
BAY = (KEY_X0 - .8, KEY_X0 + 5 * KEY_PITCH + KEY_W + .8, YF + EDGE, STRIP[2], 26.0)

# The left side's panel, as seen from the left: y, z
PANEL = (-60.5, 71.5, 11.0, 37.0)
PANEL_IN = 2.5
AC, EAR, MICJ, REMOTE = (30.5, 23.5), (6.0, 14.5), (-7.5, 14.5), (-17.5, 14.5)
VOLUME = (-41.0, 15.5, 24.0, 7.5, 2.3)  # y, z, radius, thickness, how far it stands out of the panel
VOLUME_RIBS = 72
VOLUME_TURN = math.radians(270)

HANDLE = (-63.0, 63.0, 9.0, 22.5, 28.5, 8.0, 85.0)  # x0, x1, the bar's depth, z0, z1, the arms' width and length
HANDLE_OUT = 55.0
HANDLE_R = 5.0

FEET = ((-55.0, -94.0), (55.0, -94.0), (-55.0, 59.0), (55.0, 59.0))
FOOT_R = 5.0
BATTERY = (-60.0, 60.0, -97.0, -66.0)  # the battery door, in the layout's x and y
VENT = (-36.0, 36.0, 2.0, 51.0)

TRIANGLES = 6000

DENSITY = {"top": 0.11, "strip": 0.05, "lid": 0.09, "keys": 0.07, "grille": 0.1, "side": 0.14, "end": 0.14, "under": 0.16, "well": 0.16, "flat": 2.0}
FLAT = (16.0, 16.0)
FLATS = ("black", "dark", "key", "smoke", "wheel", "rubber", "print")
KEYS_BOX = (KEY_X0, KEY_Y[0], 6 * KEY_PITCH, KEY_Y[1] - KEY_Y[0])
# chart: (the axes it is laid out along, their signs, where it starts, its size)
CHARTS = {
    "top": ((0, 1), (1, 1), (-HW, YF), (W, D)),
    "under": ((0, 1), (-1, 1), (HW, YF), (W, D)),
    "left": ((1, 2), (-1, 1), (YR, 0.0), (D, H)),
    "right": ((1, 2), (1, 1), (YF, 0.0), (D, H)),
    "front": ((0, 2), (1, 1), (-HW, 0.0), (W, H)),
    "back": ((0, 2), (-1, 1), (HW, 0.0), (W, H)),
    "grille": ((0, 1), (1, 1), (GRILLE[0], GRILLE[2]), (GRILLE[1] - GRILLE[0], GRILLE[3] - GRILLE[2])),
    "lid": ((0, 1), (1, 1), (LID[0], LID[2]), (LID[1] - LID[0], LID[3] - LID[2])),
    "keys": ((0, 1), (1, 1), KEYS_BOX[:2], KEYS_BOX[2:]),
    "strip": ((0, 1), (1, 1), (STRIP[0], STRIP[2]), (STRIP[1] - STRIP[0], STRIP[3] - STRIP[2])),
    "well": ((0, 1), (1, 1), (WELL[0], WELL[2]), (WELL[1] - WELL[0], WELL[3] - WELL[2])),
}
CLASS = {"left": "side", "right": "side", "front": "end", "back": "end"}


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


def top_z(y):
    pts = ((YR, DECK),) + SLOPE
    for (y0, z0), (y1, z1) in zip(pts, pts[1:]):
        if y >= y1:
            return z0 + (z1 - z0) * (y0 - y) / (y0 - y1) if y < y0 else z0
    return pts[-1][1]


def top_at(x, y):
    """The top with the front let down to the ledge under the keys."""
    if BAY[0] - 1e-6 <= x <= BAY[1] + 1e-6 and y <= BAY[2] + 1e-6:
        return LEDGE
    return top_z(y)


def front_y(z):
    """Where the front is at this height: the underside's chamfer."""
    y0, z0, y1, z1 = CHAMFER
    return y1 if z >= z1 else y0 + (y1 - y0) * (z - z0) / (z1 - z0)


def key_x(i):
    return KEY_X0 + i * KEY_PITCH, KEY_X0 + i * KEY_PITCH + KEY_W


if __name__ == "__main__":
    rects, s = pack()
    print("scale %.3f" % s)
    for k, r in rects.items():
        print(k, r.size(), round(r.mpp, 3))
