"""Shared dimensions, in mm, and the texture atlas. X is along the wall, -Y out
from it, Z up; the wall is y = 0. Heights are from TOP under the board's top,
so that the desk's painter finds no floor to scuff anything by. The model's
origin is the middle of the top's back edge."""

import math
import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
import atlas

SIZE = 1024
W, D, T = 1200.0, 380.0, 22.0  # the board
TOP = 1000.0
BRACKET_X = (-450.0, 450.0)  # the middle of each
BW = 30.0  # a bracket's width along the wall
LEG, ARM = 28.0, 28.0  # the leg's depth and the arm's height
LEG_H, ARM_L = 236.0, 272.0  # under the board, and out from the leg
BRACE_T, BRACE_W = 24.0, 24.0  # the brace, in the bracket's plane and across it
BRACE_RUN = 190.0  # what its outer edge covers of the leg and of the arm

# mm per texel
DENSITY = {"hi": 0.9, "mid": 1.0, "lo": 1.8, "min": 5.0}
KNOBS, DRAWERS, DRAWER_X = (), (), (0, 0)  # what desk/make_textures.py asks for

BOARDS = []  # name, node, (x0, x1, y0, y1, z0, z1), grain axis, bevel, segments, kind, {face: class}
# A brace is laid out as a board along Y with its outer face up, its ends cut at 45 degrees from that face.
# Here is where the low end of that face goes: (y, z) on the leg's front. It rises from there, out from the wall.
BRACES = {}


def board(name, box, grain, bevel=1.5, seg=1, kind="pine", **cls):
    BOARDS.append((name, "Shelf", box, grain, bevel, seg, kind, {k.replace("p", "+").replace("m", "-"): v for k, v in cls.items()}))


z1 = TOP - T
board("Board", (-W / 2, W / 2, -D, 0, z1, TOP), "x", 2.0, yp="skip", ym="hi", zm="hi")
for side, c in zip(("Left", "Right"), BRACKET_X):
    x = (c - BW / 2, c + BW / 2)
    board(f"{side}_Leg", (*x, -LEG, 0, z1 - LEG_H, z1), "z", yp="skip", zp="skip")
    board(f"{side}_Arm", (*x, -LEG - ARM_L, -LEG, z1 - ARM, z1), "y", yp="skip", zp="skip")
    x = (c - BRACE_W / 2, c + BRACE_W / 2)
    board(f"{side}_Brace", (*x, 0, BRACE_RUN * math.sqrt(2), TOP / 2, TOP / 2 + BRACE_T), "y", 1.0, yp="skip", ym="skip")
    BRACES[f"{side}_Brace"] = (-LEG, z1 - ARM - BRACE_RUN)

AXES = {"x": (1, 2), "y": (0, 2), "z": (0, 1)}  # the two axes a face is laid out along
FACES = ("z+", "z-", "y-", "y+", "x-", "x+")


def faces():
    """(board, face) -> (width, height in mm, class)."""
    out = {}
    for name, _, box, _, _, _, _, cls in BOARDS:
        for f in FACES:
            c = cls.get(f, "mid")
            if c != "skip":
                i, j = AXES[f[0]]
                out[name, f] = (box[2 * i + 1] - box[2 * i], box[2 * j + 1] - box[2 * j], c)
    return out


_cache = []


def pack():
    """The atlas: (name, face) -> Rect, and the scale on the classes."""
    if not _cache:
        _cache.append(atlas.pack(faces(), DENSITY, (), SIZE))
    return _cache[0]


if __name__ == "__main__":
    rects, s = pack()
    used = sum(r.size()[0] * r.size()[1] for r in rects.values())
    print("scale %.3f, %d rects, fill %.0f%%" % (s, len(rects), 100 * used / SIZE ** 2))
