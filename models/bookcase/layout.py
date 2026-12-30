"""Shared dimensions, in mm, and the texture atlas. X is out from the wall, Y
along it, Z up; the origin is on the floor, in the plane of the back, under
the middle. The front is +X."""

import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
import atlas

SIZE = 2048
W, D, H = 700.0, 280.0, 1790.0
T = 18.0  # the boards
SHELVES = (98.0, 436.0, 774.0, 1112.0, 1450.0)  # top surface of each, from the floor
SHELF_X = (8.0, D - 8)
BOOKS = 3  # the shelf the books stand on, counted from 0

# mm per texel
DENSITY = {"hi": 0.9, "mid": 1.0, "lo": 1.8, "min": 5.0}
KNOBS, DRAWERS, DRAWER_X = (), (), (0, 0)  # what desk/make_textures.py asks for

BOARDS = []  # name, node, (x0, x1, y0, y1, z0, z1), grain axis, bevel, segments, kind, {face: class}


def board(name, box, grain, bevel=1.5, seg=1, kind="pine", **cls):
    BOARDS.append((name, "Bookcase", box, grain, bevel, seg, kind, {k.replace("p", "+").replace("m", "-"): v for k, v in cls.items()}))


hw = W / 2
board("Case_Left", (0, D, -hw, -hw + T, 0, H), "z", 2.0, 2, xp="hi", xm="min", zm="skip")
board("Case_Right", (0, D, hw - T, hw, 0, H), "z", 2.0, 2, xp="hi", xm="min", zm="skip")
board("Case_Head", (0, D, -hw + T, hw - T, H - T, H), "y", 2.0, xp="hi", xm="min", ym="skip", yp="skip")
for i, z in enumerate(SHELVES):
    board(f"Shelf_{i + 1}", (*SHELF_X, -hw + T, hw - T, z - T, z), "y", 1.5, xp="hi", xm="skip", ym="skip", yp="skip",
          zm="lo" if z < 1200 else "mid")
board("Plinth", (D - 22, D - 10, -hw + T, hw - T, 0, SHELVES[0] - T), "y", 1.5, zp="skip", zm="skip", ym="skip", yp="skip", xm="min")
board("Case_Back", (2, 8, -hw + T, hw - T, 60, H - T), "z", 0.0, kind="hardboard_light",
      zp="skip", zm="skip", ym="skip", yp="skip", xm="min")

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
