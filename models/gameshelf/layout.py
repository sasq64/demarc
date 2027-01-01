"""Shared dimensions, in mm, and the texture atlas. X is along the wall, Y to
the wall, Z up; the origin is on the floor under the middle of the footprint.
The front is -Y."""

import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
import atlas

SIZE = 2048
W, D, H = 1600.0, 400.0, 850.0
T, TOP_T = 20.0, 25.0  # the boards, the top
OVER = 10.0  # the top over the sides and the front
PLINTH, PLINTH_BACK = 85.0, 30.0  # its height, and how far it is set back
SHELVES = (105.0, 475.0)  # top surface of each, from the floor
SHELF_IN = 4.0  # the shelves behind the sides' front edge
BACK = (192.0, 198.0)  # the hardboard, in y

# mm per texel
DENSITY = {"hi": 0.9, "mid": 1.0, "lo": 1.8, "min": 5.0}
KNOBS, DRAWERS, DRAWER_X = (), (), (0, 0)  # what desk/make_textures.py asks for

BOARDS = []  # name, node, (x0, x1, y0, y1, z0, z1), grain axis, bevel, segments, kind, {face: class}


def board(name, box, grain, bevel=1.5, seg=1, kind="pine", **cls):
    BOARDS.append((name, "GameShelf", box, grain, bevel, seg, kind, {k.replace("p", "+").replace("m", "-"): v for k, v in cls.items()}))


hw, hd = W / 2, D / 2
IN = hw - OVER - T  # the inside of a side
FRONT = -hd + OVER  # the sides' front edge
SHELF_Y = (FRONT + SHELF_IN, BACK[0])
UNDER = H - TOP_T
board("Case_Top", (-hw, hw, -hd, hd, UNDER, H), "x", 2.0, 2, zp="hi", ym="hi", zm="lo", yp="min")
board("Case_Left", (-IN - T, -IN, FRONT, hd, 0, UNDER), "z", 2.0, 2, xm="hi", ym="hi", yp="min", zm="skip", zp="skip")
board("Case_Right", (IN, IN + T, FRONT, hd, 0, UNDER), "z", 2.0, 2, xp="hi", ym="hi", yp="min", zm="skip", zp="skip")
board("Shelf_Bottom", (-IN, IN, *SHELF_Y, SHELVES[0] - T, SHELVES[0]), "x", 1.5, ym="hi", yp="skip", xm="skip", xp="skip", zm="skip")
board("Divider", (-T / 2, T / 2, *SHELF_Y, SHELVES[0], UNDER), "z", 1.5, 2, ym="hi", yp="skip", zm="skip", zp="skip")
board("Shelf_Left", (-IN, -T / 2, *SHELF_Y, SHELVES[1] - T, SHELVES[1]), "x", 1.5, ym="hi", yp="skip", xm="skip", xp="skip", zm="lo")
board("Shelf_Right", (T / 2, IN, *SHELF_Y, SHELVES[1] - T, SHELVES[1]), "x", 1.5, ym="hi", yp="skip", xm="skip", xp="skip", zm="lo")
board("Plinth", (-IN, IN, FRONT + PLINTH_BACK, FRONT + PLINTH_BACK + T, 0, PLINTH), "x", 1.5,
      zp="skip", zm="skip", xm="skip", xp="skip", yp="skip")
board("Case_Back", (-IN, IN, *BACK, PLINTH, UNDER), "x", 0.0, kind="hardboard_light",
      zp="skip", zm="skip", xm="skip", xp="skip", ym="lo", yp="min")

# The four bays, clear: (x0, x1, y0, y1, z0, z1). y0 is the sides' front edge.
BAYS = [(x0, x1, FRONT, BACK[0], z0, z1)
        for z0, z1 in ((SHELVES[0], SHELVES[1] - T), (SHELVES[1], UNDER))
        for x0, x1 in ((-IN, -T / 2), (T / 2, IN))]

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
    print("bays", BAYS)
