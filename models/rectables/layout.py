"""Shared dimensions, in mm, and the texture atlas of the rec room's dark
tables. Each piece is laid out about its own origin: on the floor under the
middle of its footprint, X right, Y back, Z up, the front at -Y."""

import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
import atlas

SIZE = 2048
BASE = (74, 44, 23)  # sRGB #4a2c17, the mean of the stained wood
ROUGH = 0.45

# node: (width, depth, height), x where it stands in the file
PIECES = {
    "Game_Table": ((1100.0, 1500.0, 740.0), -3000.0),
    "Coffee_Table": ((1200.0, 600.0, 420.0), -1000.0),
    "End_Table": ((500.0, 500.0, 500.0), 1000.0),
    "TV_Stand": ((1400.0, 500.0, 550.0), 3000.0),
}

# rounded edges: radius and segments
TOP_CORNER, TOP_CORNER_SEG = 18.0, 5  # a top's corners, seen from above
TOP_EDGE, TOP_EDGE_SEG = 6.0, 3  # a top's upper and lower rim
LEG_CORNER, LEG_CORNER_SEG = 9.0, 4  # a leg's four long edges
FOOT_EDGE = 3.0  # a leg's foot, a chamfer
RAIL_EDGE = 2.5  # aprons, shelves and panels, a chamfer
PANEL_CORNER, PANEL_CORNER_SEG = 5.0, 2  # the TV stand's sides, their upright edges

APRON_T = 22.0
GAME_FREE = (620.0, 600.0)  # free height under the apron, free width between the legs
CHAIR_W = 440.0
SHELF_TOP = {"Coffee_Table": 130.0, "End_Table": 130.0}  # the lower shelf's surface
TV = (800.0, 520.0)  # the television that stands on TV_Stand

# mm per texel before the atlas's scale
DENSITY = {"top": 1.0, "hi": 1.2, "mid": 1.7, "lo": 2.8, "min": 6.0}

BOARDS = []  # name, node, box (x0, x1, y0, y1, z0, z1), grain axis, options, {face: class}


def board(name, node, box, grain, edge=RAIL_EDGE, seg=1, corner=0.0, cseg=1, wear=0.6, **cls):
    o = dict(edge=edge, seg=seg, corner=corner, cseg=cseg, wear=wear)
    BOARDS.append((node + "." + name, node, tuple(float(v) for v in box), grain, o,
                   {k.replace("p", "+").replace("m", "-"): v for k, v in cls.items()}))


def table(node, top_t, leg, inset, apron_h, apron_in, grain, shelf=None, shelf_t=22.0):
    (W, D, H), _ = PIECES[node]
    hw, hd, under = W / 2, D / 2, H - top_t
    board("Top", node, (-hw, hw, -hd, hd, under, H), grain, TOP_EDGE, TOP_EDGE_SEG, TOP_CORNER, TOP_CORNER_SEG, 1.0,
          zp="top", zm="lo", xm="hi", xp="hi", ym="hi", yp="hi")
    lx, ly = hw - inset, hd - inset
    for sx, nx in ((-1, "L"), (1, "R")):
        for sy, ny in ((-1, "F"), (1, "B")):
            xs, ys = sorted((sx * lx, sx * (lx - leg))), sorted((sy * ly, sy * (ly - leg)))
            cls = {"x" + ("m" if sx < 0 else "p"): "hi", "x" + ("p" if sx < 0 else "m"): "mid",
                   "y" + ("m" if sy < 0 else "p"): "hi", "y" + ("p" if sy < 0 else "m"): "mid"}
            board("Leg_" + ny + nx, node, (*xs, *ys, 0, under + 8), "z", FOOT_EDGE, 1, LEG_CORNER, LEG_CORNER_SEG, 1.0,
                  zp="skip", zm="skip", **cls)
    ax, ay = hw - apron_in, hd - apron_in
    z0, z1 = under - apron_h, under + 4
    ex, ey = lx - leg + 6, ly - leg + 6  # the aprons end inside the legs
    for sy, n in ((-1, "F"), (1, "B")):
        ys = sorted((sy * ay, sy * (ay - APRON_T)))
        out, inn = ("ym", "yp") if sy < 0 else ("yp", "ym")
        board("Apron_" + n, node, (-ex, ex, *ys, z0, z1), "x", zp="skip", xm="skip", xp="skip", zm="lo", **{out: "hi", inn: "lo"})
    for sx, n in ((-1, "L"), (1, "R")):
        xs = sorted((sx * ax, sx * (ax - APRON_T)))
        out, inn = ("xm", "xp") if sx < 0 else ("xp", "xm")
        board("Apron_" + n, node, (*xs, -ey, ey, z0, z1), "y", zp="skip", ym="skip", yp="skip", zm="lo", **{out: "hi", inn: "lo"})
    if shelf:
        sx, sy = lx - leg / 2, ly - leg / 2  # its corners end inside the legs
        board("Shelf", node, (-sx, sx, -sy, sy, shelf - shelf_t, shelf), grain, 3.0, 1,
              zp="mid", zm="min", xm="mid", xp="mid", ym="mid", yp="mid")


table("Game_Table", 40.0, 70.0, 55.0, 76.0, 60.0, "y")
table("Coffee_Table", 45.0, 70.0, 30.0, 70.0, 36.0, "x", SHELF_TOP["Coffee_Table"])
table("End_Table", 40.0, 60.0, 25.0, 65.0, 31.0, "x", SHELF_TOP["End_Table"], 20.0)

# TV stand
TV_TOP_T, TV_SIDE_T, TV_PLINTH = 35.0, 25.0, 70.0
TV_SHELVES = (TV_PLINTH + 22.0, 305.0)  # the surfaces of the bottom and the middle shelf
TV_DIVIDER = (200.0, 222.0)
(_w, _d, _h), _ = PIECES["TV_Stand"]
_hw, _hd, _u = _w / 2, _d / 2, _h - TV_TOP_T
_n = "TV_Stand"
board("Top", _n, (-_hw, _hw, -_hd, _hd, _u, _h), "x", TOP_EDGE, TOP_EDGE_SEG, 12.0, 3, 1.0,
      zp="top", zm="lo", xm="hi", xp="hi", ym="hi", yp="mid")
_sx, _sy = _hw - 10, -_hd + 10  # the sides' outer and front faces, under the top's overhang
for _s, _nm in ((-1, "L"), (1, "R")):
    _xs = sorted((_s * _sx, _s * (_sx - TV_SIDE_T)))
    _o, _i = ("xm", "xp") if _s < 0 else ("xp", "xm")
    board("Side_" + _nm, _n, (*_xs, _sy, _hd, 0, _u + 4), "z", FOOT_EDGE, 1, PANEL_CORNER, PANEL_CORNER_SEG, 0.9,
          zp="skip", zm="skip", ym="hi", yp="lo", **{_o: "hi", _i: "mid"})
_ix = _sx - TV_SIDE_T + 2
board("Back", _n, (-_ix, _ix, _hd - 14, _hd - 4, TV_PLINTH - 10, _u + 4), "x", 0.0, wear=0.0,
      zp="skip", zm="skip", xm="skip", xp="skip", ym="mid", yp="lo")
board("Shelf_Bottom", _n, (-_ix, _ix, _sy + 4, _hd - 12, TV_PLINTH, TV_SHELVES[0]), "x",
      xm="skip", xp="skip", yp="skip", zp="mid", ym="hi", zm="min")
board("Shelf_Middle", _n, (-_ix, _ix, _sy + 12, _hd - 12, TV_SHELVES[1] - 20, TV_SHELVES[1]), "x",
      xm="skip", xp="skip", yp="skip", zp="mid", ym="hi", zm="lo")
board("Divider", _n, (*TV_DIVIDER, _sy + 8, _hd - 12, TV_SHELVES[0] - 2, _u + 4), "z",
      zp="skip", zm="skip", yp="skip", xm="mid", xp="mid", ym="hi")
board("Plinth", _n, (-_ix, _ix, _sy + 28, _sy + 48, 0, TV_PLINTH + 2), "x", wear=0.3,
      zp="skip", zm="skip", xm="skip", xp="skip", yp="skip", ym="mid")

AXES = {"x": (1, 2), "y": (0, 2), "z": (0, 1)}  # the two axes a face is laid out along
FACES = ("z+", "z-", "y-", "y+", "x-", "x+")


def faces():
    """(board, face) -> (width, height in mm, class)."""
    out = {}
    for name, _, box, _, _, cls in BOARDS:
        for f in FACES:
            c = cls.get(f, "mid")
            if c == "skip":
                continue
            i, j = AXES[f[0]]
            out[name, f] = (box[2 * i + 1] - box[2 * i], box[2 * j + 1] - box[2 * j], c)
    return out


_cache = {}


def pack():
    """The atlas: (board, face) -> Rect, and the scale on the classes' texel sizes."""
    if not _cache:
        _cache["r"] = atlas.pack(faces(), DENSITY, (), SIZE)
    return _cache["r"]


if __name__ == "__main__":
    rects, s = pack()
    used = sum(r.size()[0] * r.size()[1] for r in rects.values())
    print("scale %.3f, %d rects, fill %.0f%%" % (s, len(rects), 100 * used / SIZE ** 2))
