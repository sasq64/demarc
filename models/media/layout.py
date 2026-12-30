"""Sizes in mm of the four media, their pieces and each one's texture atlas. A model's own frame has it lying on
its back: X across, Y up the label, Z through it; the origin is in the middle of the back."""

import math
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, ".."))
import atlas

SIZE = 1024
LABEL_SIZE = 512
AXES = {"x": (1, 2), "y": (0, 2), "z": (0, 1)}  # the two axes a face is laid out along
FLAT = (12.0, 12.0)  # one colour all over: UVs go to its middle
LIFT = 0.05  # a label over the plastic


def circle(cx, cy, r, n, start=0.0):
    return [(cx + r * math.cos(start + 2 * math.pi * i / n), cy + r * math.sin(start + 2 * math.pi * i / n)) for i in range(n)]


def rrect(x0, x1, y0, y1, r, n=3):
    """Counterclockwise from the right end of the lower edge."""
    out = []
    for cx, cy, a in ((x1 - r, y0 + r, -90), (x1 - r, y1 - r, 0), (x0 + r, y1 - r, 90), (x0 + r, y0 + r, 180)):
        out += [(cx + r * math.cos(math.radians(a + 90 * i / n)), cy + r * math.sin(math.radians(a + 90 * i / n))) for i in range(n + 1)]
    return out


def stadium(x0, x1, y0, y1, n=6):
    """Round at both ends of its longer side."""
    r = min(x1 - x0, y1 - y0) / 2
    return rrect(x0, x1, y0, y1, r - 1e-4, n)


class Cassette:
    W, H, T, BODY = 100.4, 63.8, 12.0, 8.7
    X, Y = W / 2, H / 2
    Z0, Z1 = (T - BODY) / 2, (T + BODY) / 2
    HUB = (21.25, 2.8)  # the right one
    HUB_HOLE, HUB_OUT, HUB_IN, TEETH = 5.6, 11.0, 4.7, 3.5
    PACKS = (22.0, 12.5)  # the tape on the left and the right hub
    WINDOW = (-11.2, 11.2, HUB[1] - 6.4, HUB[1] + 6.4)
    BULGE_Y, BULGE_EDGE, BULGE_IN = -Y + 14.2, 34.75, 31.5  # where it ends, half its width at the edge and there
    HOLES = ((24.9, -Y + 3.9, 2.7), (14.4, -Y + 5.0, 2.0))  # x, y, r: each also at -x
    ROLLER = (40.5, -Y + 5.9, 3.2)
    SCREWS = ((-47.6, -Y + 2.3), (47.6, -Y + 2.3), (-45.5, Y - 4.2), (45.5, Y - 4.2))
    SCREW_MID, SCREW_R = (0.0, -Y + 9.7), 1.9
    TAPE = (4.1, 7.9)  # in Z
    LABEL = (-44.5, 44.5, -15.5, 23.5)
    LABEL_HOLE = (-29.0, 29.0, HUB[1] - 8.5, HUB[1] + 8.5)

    @classmethod
    def bulge_half(c, y):
        return c.BULGE_EDGE + (c.BULGE_IN - c.BULGE_EDGE) * (y + c.Y) / (c.BULGE_Y + c.Y)


class Floppy525:
    W, T = 133.35, 1.6
    X = W / 2
    HUB, DISK_HOLE, DISK = 19.55, 14.3, 65.0
    SLOT = (-6.2, 6.2, -63.1, -28.3)
    INDEX = (24.7, -6.5, 3.0)
    NOTCH = (X - 3.5, 29.8, 35.8)  # write protect: how far in, from y to y
    RELIEF = (14.1, 1.4)  # two in the lower edge: x, r
    DISK_Z = (0.6, 1.0)
    LABEL = (-X + 8.0, -X + 109.6, X - 45.1, X - 7.0)
    FLAP, DOTS = 12.0, 7.1  # the back's folded flaps and their welds, from the edge


class Floppy35:
    W, H, T = 90.0, 94.0, 3.3
    X, Y = W / 2, H / 2
    CUT = 4.0  # the corner at +X +Y
    SHUTTER = (-23.2, 23.6, 17.1, Y + 0.15, -0.15, T + 0.15)
    SHUTTER_WINDOW = (4.6, 16.2, 19.0, 42.7)
    TRAVEL = (-35.7, 23.6, 16.7, Y)  # the recess the shutter slides in
    PROTECT = (-42.0, -37.6, -37.2, -33.7)  # the write protect hole
    HUB, HUB_R, HUB_GAP = (0.0, 0.8), 12.25, 13.2
    LABEL = (-35.3, 34.7, -45.5, 8.5)
    RECESS = (-36.1, 35.5, -Y, 10.3)
    BAND = (-36.0, 36.3, -45.5, -32.0)  # the back's recess for the label's fold
    ARROW = (-40.1, 34.2, 41.0)  # x, from y to y


class Cartridge:
    W, L, T = 68.5, 89.0, 20.0
    X, Y = W / 2, L / 2
    ROUND, END = 2.5, 4.0  # the upright edges, and the two of the far end
    BAND = (Y - 33.3, Y - 11.3)  # the ribbed part, in Y
    RIBS, RIB_IN, BAND_DEEP = 5, 5.7, 0.8
    MOUTH = (29.2, 5.3, 14.7, 10.5)  # half its width, from z to z, how deep
    PCB = (-28.2, 28.2, -Y + 1.5, -Y + 11.0, 9.2, 10.8)
    FINGERS, PITCH = 22, 2.54
    LABEL = (-27.15, 27.15, Y - 29.1, Y - 15.9)
    LABEL_R = 2.0
    SCREW = (0.0, 5.0, 2.2)


C, F5, F3, K = Cassette, Floppy525, Floppy35, Cartridge

# model -> piece -> (node, box, {face: class}); faces not named take the piece's one colour.
PIECES = {
    "cassette": {
        "body": ("Shell", (-C.X, C.X, -C.Y, C.Y, C.Z0, C.Z1), {"z+": "face", "z-": "face"}),
        "bulge": ("Shell", (-C.BULGE_EDGE, C.BULGE_EDGE, -C.Y, C.BULGE_Y, 0, C.T), {"z+": "face", "z-": "face", "y-": "face"}),
        "hub": ("Fixed", None, {}), "pack": ("Fixed", None, {}), "roller": ("Fixed", None, {}), "pad": ("Fixed", None, {}),
        "screw": ("Fixed", None, {}),
    },
    "floppy525": {
        "jacket": ("Fixed", (-F5.X, F5.X, -F5.X, F5.X, 0, F5.T), {"z+": "face", "z-": "face"}),
        "disk": ("Fixed", None, {}),
    },
    "floppy35": {
        "shell": ("Shell", (-F3.X, F3.X, -F3.Y, F3.Y, 0, F3.T), {"z+": "face", "z-": "face"}),
        "shutter": ("Fixed", F3.SHUTTER, {"z+": "face", "z-": "face"}),
        "hub": ("Fixed", (-F3.HUB_R, F3.HUB_R, F3.HUB[1] - F3.HUB_R, F3.HUB[1] + F3.HUB_R, 0, 0), {"z-": "face"}),
    },
    "cartridge": {
        "shell": ("Shell", (-K.X, K.X, -K.Y, K.Y, 0, K.T), {"z+": "face", "z-": "face", "x+": "side", "x-": "side", "y+": "side", "y-": "side"}),
        "mouth": ("Shell", None, {}),
        "pcb": ("Fixed", K.PCB, {"z+": "face", "z-": "face"}),
    },
}
# mm per texel, before the atlas is made to fit
DENSITY = {"face": 0.1, "side": 0.14, "flat": 2.0}
# model -> label node -> (x0, x1, y0, y1, z, whether it is on the back)
LABELS = {
    "cassette": {"Label": (*C.LABEL, C.Z1, False), "Label_B": (*C.LABEL, C.Z0, True)},
    "floppy525": {"Label": (*F5.LABEL, F5.T, False)},
    "floppy35": {"Label": (*F3.LABEL, F3.T, False)},
    "cartridge": {"Label": (*K.LABEL, K.T, False)},
}
ROOTS = {"cassette": "Cassette", "floppy525": "Floppy525", "floppy35": "Floppy35", "cartridge": "Cartridge"}
SIZES = {"cassette": (C.W, C.H, C.T), "floppy525": (F5.W, F5.W, F5.T), "floppy35": (F3.W, F3.H, F3.SHUTTER[5] - F3.SHUTTER[4]),
         "cartridge": (K.W, K.L, K.T)}
TRIANGLES = {"cassette": 2000, "floppy525": 700, "floppy35": 400, "cartridge": 500}


def faces(model):
    out = {}
    for piece, (_, box, parts) in PIECES[model].items():
        for f, cls in parts.items():
            i, j = AXES[f[0]]
            out[piece, f] = (box[2 * i + 1] - box[2 * i], box[2 * j + 1] - box[2 * j], cls)
        out[piece, "flat"] = (*FLAT, "flat")
    return out


_cache = {}


def pack(model):
    if model not in _cache:
        _cache[model] = atlas.pack(faces(model), DENSITY, ("flat",), SIZE)
    return _cache[model]


if __name__ == "__main__":
    for m in PIECES:
        rects, s = pack(m)
        used = sum(r.size()[0] * r.size()[1] for r in rects.values())
        print("%s: %.3f mm a texel on its faces, %d rects, fill %.0f%%" % (m, s * DENSITY["face"], len(rects), 100 * used / SIZE ** 2))
