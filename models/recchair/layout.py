"""Shared dimensions, in mm, and the texture atlas. X is across, the sitter
looks to +Y, Z up; the origin is on the floor under the middle of the footprint."""

import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
import atlas

SIZE = 1024
W, D, H = 430.0, 453.0, 855.0
SEAT, SEAT_T = 450.0, 24.0  # the seat's top and its thickness
LEG_W, LEG_D = 34.0, 48.0  # a leg across and from the side
POST_TOP = 30.0  # a back post's depth at its top; it narrows from TAPER_Z, the back face staying upright
TAPER_Z = 470.0
RAIL_H, RAIL_T = 65.0, 20.0  # the seat frame
STR_H, STR_T, STR_Z = 28.0, 20.0, 150.0  # the stretchers, and their underside
SLAT_H, SLAT_T, SLAT_BOW = 60.0, 15.0, 9.0
SLAT_TOPS = (840.0, 755.0, 670.0)
SLAT_CUTS = 8  # pieces along a slat's bow

# mm per texel
DENSITY = {"hi": 0.9, "mid": 1.0, "lo": 1.8, "min": 5.0}
KNOBS, DRAWERS, DRAWER_X = (), (), (0, 0)  # what desk/make_textures.py asks for

BOARDS = []  # name, node, (x0, x1, y0, y1, z0, z1), grain axis, bevel, segments, kind, {face: class}
CUTS = {}  # name -> [(axis, at)]: edge loops made before the UVs are taken
POSTS = []  # the boards that narrow upwards
SLATS = []  # the boards that are bowed back


def board(name, box, grain, bevel=1.5, seg=1, kind="pine", **cls):
    BOARDS.append((name, "Chair", box, grain, bevel, seg, kind, {k.replace("p", "+").replace("m", "-"): v for k, v in cls.items()}))


def post_front(z):
    """Where a back post's front face is at a height."""
    t = min(max((z - TAPER_Z) / (H - TAPER_Z), 0), 1)
    return Y0 + LEG_D - (LEG_D - POST_TOP) * t


hw = W / 2
Y0, Y1 = -D / 2, D / 2
FRONT = Y1 - 6  # the front legs' face; the seat is proud of it
under = SEAT - SEAT_T
xin = hw - LEG_W
for s, side in ((-1, "L"), (1, "R")):
    x = sorted((s * hw, s * xin))
    board(f"Post_{side}", (*x, Y0, Y0 + LEG_D, 0, H), "z", 3.0, 2, zm="skip", yp="hi", **{"xm" if s < 0 else "xp": "hi"})
    CUTS[f"Post_{side}"] = [(2, TAPER_Z)]
    POSTS.append(f"Post_{side}")
    board(f"Foreleg_{side}", (*x, FRONT - LEG_D, FRONT, 0, under), "z", 3.0, 2, zm="skip", zp="skip")
    x = sorted((s * (hw - 2), s * (hw - 2 - RAIL_T)))
    board(f"Rail_{side}", (*x, Y0 + LEG_D, FRONT - LEG_D, under - RAIL_H, under), "y", zp="skip", ym="skip", yp="skip")
    x = sorted((s * (hw - 7), s * (hw - 7 - STR_T)))
    board(f"Stretcher_{side}", (*x, Y0 + LEG_D, FRONT - LEG_D, STR_Z, STR_Z + STR_H), "y", ym="skip", yp="skip")
board("Rail_Front", (-xin, xin, FRONT - 4 - RAIL_T, FRONT - 4, under - RAIL_H, under), "x", zp="skip", xm="skip", xp="skip")
board("Rail_Back", (-xin, xin, Y0 + LEG_D - 4 - RAIL_T, Y0 + LEG_D - 4, under - RAIL_H, under), "x", zp="skip", xm="skip", xp="skip")
board("Stretcher_Mid", (-(hw - 7 - STR_T), hw - 7 - STR_T, -STR_T / 2, STR_T / 2, STR_Z, STR_Z + STR_H), "x", xm="skip", xp="skip")
board("Seat", (-hw + 2, hw - 2, Y0 + LEG_D, Y1, under, SEAT), "y", 5.0, 2, zp="hi", zm="lo", ym="lo")
for i, top in enumerate(SLAT_TOPS):
    name = f"Slat_{i + 1}"
    y = post_front(top) - 2
    board(name, (-xin, xin, y - SLAT_T, y, top - SLAT_H, top), "x", 2.0, yp="hi", xm="skip", xp="skip")
    CUTS[name] = [(0, -xin + 2 * xin * k / SLAT_CUTS) for k in range(1, SLAT_CUTS)]
    SLATS.append(name)


def bow(x):
    """How far back a slat is at x."""
    return SLAT_BOW * (1 - (x / xin) ** 2)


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
