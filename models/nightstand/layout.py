"""Sizes of the nightstand in mm. Origin on the floor under the middle of the
590 x 440 footprint, front to -y, z up."""

import math
import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
import atlas

SIZE = 1024
W, D, H = 590.0, 440.0, 600.0  # overall, handles not counted
R = 30.0  # plan radius of the vertical corners
SEG = 8  # segments of a corner
LIP = 2.0  # the top stands out over the body all round
TOP_T, TOP_R = 24.0, 16.0  # top slab and the radius of its upper edge
PLINTH_H = 68.0  # the base, flush with the body under a dark reveal
BASE_IN, BASE_R = 1.0, 5.0  # set in from the body, radius of its upper edge
REVEAL, REVEAL_IN = 3.0, 6.0  # the gap between base and body, and how far in its back is
FOOT_R = 3.0  # radius of the body's lower edge
FRONT = -D / 2 + LIP  # the body's front plane
STRIP = 6.0  # flat part of the upright strip, beside the corner's radius
OPEN_X = W / 2 - R - STRIP  # half width of the opening
ZO0, ZO1 = PLINTH_H + 12.5, H - TOP_T - 6  # the opening
IN_BACK = D / 2 - LIP - 8  # inside face of the back
FACE = FRONT + 4  # the drawer fronts' plane, set in behind the strips
FRONT_W, FRONT_T, FRONT_BEVEL = 2 * OPEN_X - 4, 18.0, 4.0
RIDGES, RIDGE, RIDGE_OUT = 4, 8.0, 3.5  # half-round beads under a front, and how far they stand out of its face
BEAD_SEG, BEAD_END = 6, 3.0  # segments of a bead, length of its rounded end
# top, bottom of the flat front, bottom of the band
DRAWERS = [(568.0, 427.0, 395.0), (392.0, 257.0, 225.0), (222.0, 83.0, 83.0)]
TRAVEL = 270.0
BOX_W, BOX_L, WALL, FLOOR = FRONT_W - 30, 380.0, 12.0, 6.0
BOX_DROP, BOX_RISE = 22.0, 6.0  # box below the front's top, above the flat front's bottom
# A handle is a finger pull: a D-shaped flap, flat edge up, that hangs outwards from a short neck.
HANDLE_X, HANDLE_L, HANDLE_T = 23.5, 32.5, 6.0  # half width, length and thickness of the flap
HANDLE_TILT = math.radians(40)  # of the flap, from hanging straight down
HANDLE_A = 7.0  # where the flap's inner face starts, out from the front
NECK_X, NECK_OUT, NECK_Z = 15.0, 10.0, 10.0  # half width, length, height
HANDLE_TOP = 15.0  # the neck's top below the front's top
HANDLE_RIM, ARC = 2.0, 12


def flap(u, t, w):
    """(x, out from the front, down from the neck's top) of a point of the flap: u across, t down along it, w through it."""
    s, c = math.sin(HANDLE_TILT), math.cos(HANDLE_TILT)
    return (u, HANDLE_A + w * c + t * s, 2 - w * s + t * c)


def flap_outline(i):
    """The D at an inset, as (u, t), from the top left round the bottom."""
    x, y = HANDLE_X - i, HANDLE_L - HANDLE_X
    arc = [(-x * math.cos(math.pi * k / ARC), y + x * math.sin(math.pi * k / ARC)) for k in range(1, ARC)]
    return [(-x, i), (-x, y)] + arc + [(x, y), (x, i)]


FLAP_RINGS = [(HANDLE_T, HANDLE_RIM), (HANDLE_T - HANDLE_RIM, 0), (HANDLE_RIM, 0), (0, HANDLE_RIM)]  # (w, inset), outer face first
HANDLE_OUT = max(flap(u, t, w)[1] for w, i in FLAP_RINGS for u, t in flap_outline(i))  # how far a handle stands out of the front

LABEL, LABEL_Y, LABEL_Z = 44.0, 62.0, 40.0  # disc's square, behind the front, below the box's top

AXES = {"x": (1, 2), "y": (0, 2), "z": (0, 1)}
DENSITY = {"shell": 2.1, "front": 1.3, "edge": 2.5, "box": 3.4, "in": 5.0, "band": 1.0, "handle": 0.5, "label": 0.4}


def origin(i):
    top, _, bottom = DRAWERS[i]
    return (0.0, FACE, (top + bottom) / 2)


def box_z(i):
    top, flat, _ = DRAWERS[i]
    return flat + BOX_RISE, top - BOX_DROP


def boards():
    """(name, node, (x0, x1, y0, y1, z0, z1), bevel, {face: class}); faces left out are not built."""
    out = []
    y0 = FACE + FRONT_T
    for i, (top, flat, _) in enumerate(DRAWERS):
        n, node = i + 1, "Drawer_%d" % (i + 1)
        zb, zt = box_z(i)
        e = {k: "edge" for k in ("x-", "x+", "y+", "z-", "z+")}
        out.append(("Front_%d" % n, node, (-FRONT_W / 2, FRONT_W / 2, FACE, y0, flat, top), FRONT_BEVEL, dict(e, **{"y-": "front"})))
        for s, x in (("L", -BOX_W / 2), ("R", BOX_W / 2 - WALL)):
            out.append(("Side%s_%d" % (s, n), node, (x, x + WALL, y0, y0 + BOX_L, zb, zt), 0, {"x-": "box", "x+": "box", "z+": "edge", "y+": "edge"}))
        xi = BOX_W / 2 - WALL
        out.append(("Back_%d" % n, node, (-xi, xi, y0 + BOX_L - WALL, y0 + BOX_L, zb, zt), 0, {"y-": "box", "y+": "box", "z+": "edge"}))
        out.append(("Floor_%d" % n, node, (-xi, xi, y0, y0 + BOX_L - WALL, zb, zb + FLOOR), 0, {"z-": "box", "z+": "box"}))
    return out


def label_quad():
    zt = box_z(0)[1]
    x = -BOX_W / 2 + WALL + 0.4
    y = FACE + FRONT_T + LABEL_Y
    return x, y - LABEL / 2, y + LABEL / 2, zt - LABEL_Z - LABEL / 2, zt - LABEL_Z + LABEL / 2


def ring(inset, r):
    """Outline at an inset from the 590 x 440 box, corners of radius r, from the back's middle by the left side
    (x-), the front and the right side. Every ring has the same number of points."""
    hx, hy = W / 2 - inset, D / 2 - inset
    pts = [(0.0, hy)]
    for cx, cy, a0 in ((-1, 1, 90), (-1, -1, 180), (1, -1, 270), (1, 1, 0)):
        if (cx, cy) == (1, -1):
            pts += [(-OPEN_X, -hy), (OPEN_X, -hy)]
        for k in range(SEG + 1):
            a = math.radians(a0 + 90 * k / SEG)
            pts.append((cx * (hx - r) + r * math.cos(a), cy * (hy - r) + r * math.sin(a)))
    return pts


def profile():
    """(inset, z, corner radius) of each ring, from the floor to the top's flat."""
    b = LIP
    zb = PLINTH_H - REVEAL
    p = [(b + BASE_IN, 0), (b + BASE_IN, zb - BASE_R), (b + BASE_IN + BASE_R * 0.3, zb - BASE_R * 0.3), (b + BASE_IN + BASE_R, zb),
         (b + REVEAL_IN, zb), (b + REVEAL_IN, PLINTH_H), (b + FOOT_R, PLINTH_H), (b + FOOT_R * 0.3, PLINTH_H + FOOT_R * 0.3),
         (b, PLINTH_H + FOOT_R), (b, ZO0), (b, ZO1), (b, H - TOP_T), (0, H - TOP_T), (0, H - TOP_R)]
    for k in range(1, 5):
        a = math.radians(22.5 * k)
        p.append((TOP_R * (1 - math.cos(a)), H - TOP_R + TOP_R * math.sin(a)))
    return [(i, z, R - i) for i, z in p]


BODY_RING = 9  # the ring whose length is the sweep chart's width
OPEN_STEP = 9  # the step of the profile that has the opening


def lengths(pts):
    out = [0.0]
    for a, b in zip(pts, pts[1:]):
        out.append(out[-1] + math.hypot(b[0] - a[0], b[1] - a[1]))
    return out


def sweep_uv():
    """s of each ring point (with the closing one) and t of each ring, in mm."""
    b = profile()[BODY_RING]
    r = ring(b[0], b[2])
    return lengths(r + r[:1]), lengths([(p[0], p[1]) for p in profile()])


def band_profile(scale=1.0):
    """(depth behind the face, mm below the flat front) of the beaded band, top to bottom; `scale` flattens the beads."""
    r, n = RIDGE / 2, BEAD_SEG
    d0 = r - RIDGE_OUT
    p = []
    for k in range(RIDGES):
        for j in range(n + (k == RIDGES - 1)):
            a = math.pi * j / n
            p.append((d0 - scale * r * math.sin(a), k * RIDGE + r - r * math.cos(a)))
    return p + [(FRONT_T, RIDGES * RIDGE)]


def faces():
    f = {}
    s, t = sweep_uv()
    f["Shell", "sweep"] = (s[-1], t[-1], "shell")
    f["Shell", "cap"] = (W, D, "shell")
    ih, idp = ZO1 - ZO0, IN_BACK - FRONT
    for k, (p, q) in {"x-": (idp, ih), "x+": (idp, ih), "z-": (2 * OPEN_X, idp), "z+": (2 * OPEN_X, idp), "y+": (2 * OPEN_X, ih)}.items():
        f["In", k] = (p, q, "in")
    for name, _, box, _, cls in boards():
        for k, c in cls.items():
            i, j = AXES[k[0]]
            f[name, k] = (box[2 * i + 1] - box[2 * i], box[2 * j + 1] - box[2 * j], c)
    for i, (_, flat, bottom) in enumerate(DRAWERS):
        if flat > bottom:
            f["Band_%d" % (i + 1), "p"] = (FRONT_W, lengths(band_profile())[-1], "band")
        f["Handle_%d" % (i + 1), "s"] = (2 * HANDLE_X + 8, HANDLE_L + 8, "handle")
        f["Handle_%d" % (i + 1), "t"] = (2 * HANDLE_X + 12, HANDLE_L + 12, "handle")
        f["Handle_%d" % (i + 1), "u"] = (2 * NECK_X, 36.0, "handle")
    f["Label", "x+"] = (LABEL, LABEL, "label")
    return f


def pack():
    return atlas.pack(faces(), DENSITY, fixed=("label", "handle"), size=SIZE)


if __name__ == "__main__":
    r, s = pack()
    print("scale", s, len(r))
