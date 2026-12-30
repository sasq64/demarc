"""Shared dimensions, in mm, and the texture atlas. X right, Y back, Z up; the
origin is on the floor under the middle of the top. The front is -Y."""

import math

SIZE = 2048
PAD = 3
TOP_W, TOP_D, TOP_Z, TOP_T = 1400.0, 750.0, 720.0, 30.0
UNDER = TOP_Z - TOP_T
LEG = 55.0
PED = (305.0, 685.0)  # the drawer unit's outer faces
FRONT = -345.0  # front face of the legs and the drawer unit
GAP = 3.0
DRAWERS = ((512.0, 669.0), (319.0, 509.0), (91.0, 316.0))  # z0, z1 of each front, top first
DRAWER_X = (PED[0] + 21, PED[1] - 21)
DRAWER_Y = (FRONT + 1, 270.0)
FRONT_T = 18.0
TRAVEL = 450.0
KNOB = ((9, 0), (9, 7), (12, 10.5), (19, 13.5), (21, 17), (20, 21), (16, 24.2), (9, 26), (0, 26.5))  # radius, height
KNOB_RIM = 4  # the profile point where the unrolled strip ends and the disc starts
KNOB_SEG = 24
KNEE = (-300.0, 300.0, 620.0)  # x0, x1, height that must stay free

# mm per texel
DENSITY = {"top": 0.8, "hi": 0.9, "knob": 0.6, "mid": 1.0, "box": 1.7, "lo": 2.4, "min": 5.0}
SCALED = ("mid", "box", "lo", "min")

BOARDS = []  # name, node, (x0, x1, y0, y1, z0, z1), grain axis, bevel, segments, kind, {face: class}


def board(name, node, box, grain, bevel=1.5, seg=1, kind="pine", **cls):
    BOARDS.append((name, node, box, grain, bevel, seg, kind, {k.replace("p", "+").replace("m", "-"): v for k, v in cls.items()}))


hw, hd = TOP_W / 2, TOP_D / 2
board("Top", "Desk_Body", (-hw, hw, -hd, hd, UNDER, TOP_Z), "x", 4.0, 3,
      zp="top", zm="min", ym="hi", yp="lo")
lx0, lx1 = -hw + 15, -hw + 15 + LEG
by = -FRONT
for n, y0 in (("Leg_Front", FRONT), ("Leg_Back", by - LEG)):
    board(n, "Desk_Body", (lx0, lx1, y0, y0 + LEG, 0, UNDER + 8), "z", 3.0, 2, zp="skip", zm="skip")
rx0, rx1 = lx0 + 16, lx1 - 16
board("Rail_Left", "Desk_Body", (rx0, rx1, FRONT + LEG - 5, by - LEG + 5, 612, UNDER + 8), "y", 2.0, zp="skip", ym="skip", yp="skip")
board("Stretcher_Left", "Desk_Body", (rx0, rx1, FRONT + LEG - 5, by - LEG + 5, 160, 215), "y", 2.0, ym="skip", yp="skip", zm="lo")
board("Apron", "Desk_Body", (lx1 - 5, PED[0] + 5, FRONT + 11, FRONT + 33, 632, UNDER + 8), "x", 2.0, zp="skip", xm="skip", xp="skip", yp="lo", zm="lo")
board("Rail_Back", "Desk_Body", (lx1 - 5, PED[0] + 5, by - 33, by - 11, 622, UNDER + 8), "x", 2.0, zp="skip", xm="skip", xp="skip", yp="lo", zm="lo")
board("Side_Left", "Desk_Body", (PED[0], PED[0] + 18, FRONT, by, 0, UNDER + 8), "z", 2.0, 2, zp="skip", zm="skip", xp="lo", yp="lo")
board("Side_Right", "Desk_Body", (PED[1] - 18, PED[1], FRONT, by, 0, UNDER + 8), "z", 2.0, 2, zp="skip", zm="skip", xm="lo", yp="lo")
ix0, ix1 = PED[0] + 13, PED[1] - 13
board("Ped_Rail", "Desk_Body", (ix0, ix1, FRONT + 1, FRONT + 60, 672, UNDER + 8), "x", 1.5, zp="skip", xm="skip", xp="skip", yp="min", zm="lo")
board("Ped_Bottom", "Desk_Body", (ix0, ix1, FRONT + 3, by - 10, 70, 88), "y", 1.5, xm="skip", xp="skip", yp="skip", zp="lo", zm="min")
board("Plinth", "Desk_Body", (ix0, ix1, FRONT + 20, FRONT + 38, 0, 75), "x", 1.5, zp="skip", zm="skip", xm="skip", xp="skip", yp="min")
board("Ped_Back", "Desk_Body", (ix0, ix1, by - 20, by - 14, 60, UNDER + 8), "z", 0.0, kind="hardboard", zp="skip", zm="skip", xm="skip", xp="skip", ym="lo", yp="min")

KNOBS = []  # name, node, x, y of the drawer's face, z
for i, (z0, z1) in enumerate(DRAWERS):
    d, node = f"D{i + 1}_", f"Drawer_{i + 1}"
    x0, x1 = DRAWER_X
    y0, y1 = DRAWER_Y
    b0, b1 = z0 + 12, z1 - 15
    board(d + "Front", node, (x0 - 16 + GAP, x1 + 16 - GAP, y0, y0 + FRONT_T, z0, z1), "x", 2.0, 2, ym="hi", yp="lo")
    for n, a, b in (("Side_L", x0, x0 + 12), ("Side_R", x1 - 12, x1)):
        board(d + n, node, (a, b, y0 + FRONT_T - 2, y1, b0, b1), "y", 1.0, kind="raw", ym="skip", xm="box", xp="box", zp="box", zm="min", yp="lo")
    board(d + "Back", node, (x0 + 9, x1 - 9, y1 - 13, y1 - 2, b0, b1 - 5), "x", 1.0, kind="raw", xm="skip", xp="skip", ym="lo", yp="lo", zp="lo", zm="min")
    board(d + "Bottom", node, (x0 + 9, x1 - 9, y0 + FRONT_T - 3, y1 - 8, b0 + 8, b0 + 13), "y", 0.0, kind="hardboard_light",
          xm="skip", xp="skip", ym="skip", yp="skip", zp="lo", zm="min")
    KNOBS.append((d + "Knob", node, (x0 + x1) / 2, y0, (z0 + z1) / 2))

AXES = {"x": (1, 2), "y": (0, 2), "z": (0, 1)}  # the two axes a face is laid out along
FACES = ("z+", "z-", "y-", "y+", "x-", "x+")
STRIP_R = KNOB[KNOB_RIM][0]


def knob_arc():
    """Length along the profile up to each point."""
    s = [0.0]
    for (r0, h0), (r1, h1) in zip(KNOB, KNOB[1:]):
        s.append(s[-1] + math.hypot(r1 - r0, h1 - h0))
    return s


def faces():
    """(board or knob, face) -> (width, height in mm, class)."""
    out = {}
    for name, _, box, _, _, _, _, cls in BOARDS:
        for f in FACES:
            c = cls.get(f, "mid")
            if c == "skip":
                continue
            i, j = AXES[f[0]]
            out[name, f] = (box[2 * i + 1] - box[2 * i], box[2 * j + 1] - box[2 * j], c)
    for k in KNOBS:
        out[k[0], "disc"] = (2 * STRIP_R + 2, 2 * STRIP_R + 2, "knob")
        out[k[0], "strip"] = (2 * math.pi * STRIP_R, knob_arc()[KNOB_RIM], "knob")
    return out


class Rect:
    def __init__(s, x, y, P, Q, mpp, rot):
        s.x, s.y, s.P, s.Q, s.mpp, s.rot = x, y, P, Q, mpp, rot

    def size(s):
        w, h = math.ceil(s.P / s.mpp) + 2 * PAD, math.ceil(s.Q / s.mpp) + 2 * PAD
        return (h, w) if s.rot else (w, h)

    def px(s, p, q):
        """Face coordinates in mm to atlas column and row. Works on arrays."""
        if s.rot:
            return s.x + PAD + (s.Q - q) / s.mpp, s.y + PAD + (s.P - p) / s.mpp
        return s.x + PAD + p / s.mpp, s.y + PAD + (s.Q - q) / s.mpp

    def mm(s, col, row):
        if s.rot:
            return s.P - (row - s.y - PAD) * s.mpp, s.Q - (col - s.x - PAD) * s.mpp
        return (col - s.x - PAD) * s.mpp, s.Q - (row - s.y - PAD) * s.mpp

    def uv(s, p, q):
        c, r = s.px(p, q)
        return c / SIZE, 1 - r / SIZE


def _pack(scale):
    fs = faces()
    sky = [0] * SIZE
    out = {}

    def place(key, rot_ok=True):
        P, Q, c = fs[key]
        mpp = DENSITY[c] * (scale if c in SCALED else 1)
        best = None
        for rot in (False, True) if rot_ok else (False,):
            r = Rect(0, 0, P, Q, mpp, rot)
            w, h = r.size()
            x = 0
            while x + w <= SIZE:
                y = max(sky[x:x + w])
                if y + h <= SIZE and (best is None or (y + h, x) < best[0]):
                    best = ((y + h, x), x, y, rot, w, h)
                # skip to where the skyline next changes
                nx = x + 1
                while nx + w <= SIZE and sky[nx] == sky[x]:
                    nx += 1
                x = nx
        if best is None:
            return False
        _, x, y, rot, w, h = best
        out[key] = Rect(x, y, P, Q, mpp, rot)
        for i in range(x, x + w):
            sky[i] = y + h
        return True

    place(("Top", "z+"), False)
    rest = sorted((k for k in fs if k != ("Top", "z+")),
                  key=lambda k: -max(fs[k][0], fs[k][1]) / (DENSITY[fs[k][2]] * (scale if fs[k][2] in SCALED else 1)))
    for k in rest:
        if not place(k):
            return None
    return out


_cache = {}


def pack():
    """The atlas: (name, face) -> Rect, and the scale on the coarser classes."""
    if not _cache:
        lo, hi = 0.5, 4.0
        for _ in range(12):
            mid = (lo + hi) / 2
            if _pack(mid):
                hi = mid
            else:
                lo = mid
        _cache["r"] = (_pack(hi), hi)
    return _cache["r"]


if __name__ == "__main__":
    rects, s = pack()
    used = sum(r.size()[0] * r.size()[1] for r in rects.values())
    print("scale %.3f, %d rects, fill %.0f%%" % (s, len(rects), 100 * used / SIZE ** 2))
