"""Shared dimensions, in mm, and the texture atlas. X right, Y back, Z up from the table; the origin is on the
table under the middle of the footprint. The tall end, with the label and the finger hole, is -Y; the low end +Y."""

import math
import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
import atlas

SIZE = 1024  # the base colour; normals and occlusion are half of it
W, D, H = 75.0, 245.0, 310.0
HW, HD = W / 2, D / 2
T = 2.0  # walls and floor
LOW = 126.0  # the low end's height
FLAT = 22.0  # the side walls' top is level this far from the tall end, and slopes from there to the low end

# The lattice: rows of upright slots between level bands, the same rows on the sides and the low end
ROW0, ROW_H, BAND, ROWS = 12.0, 28.0, 9.0, 8
TOP_EDGE = 12.0  # solid under the walls' top, measured upright
MIN_SLOT = 8.0  # a slot cut shorter than this by the slope is left out
SIDE = (12.0, 18, 7.0)  # solid at each end, slots in a row, a slot's width
END = (10.0, 5, 7.0)  # the same for the low end

HOLE = (0.0, 42.0, 11.0)  # the finger hole in the tall end: x, z, radius
HOLE_SEG = 16
LABEL = (-25.0, 25.0, 110.0, 260.0)  # on the tall end: x0, x1, z0, z1
LIFT = 0.1

# The magazines: A4, standing on the short edge with the spine to the low end. One's own axes are those of
# models/media: X across the cover from the spine (at -X), Y up the page, Z through it from the back cover (0)
# to the front (MAG[2]); its origin is the middle of the back cover.
MAG = (210.0, 297.0, 5.0)
CAPACITY = 13
PITCH = 5.4
K = 10  # triangles of each stand-in: front cover, spine, top, fore-edge, back cover
COVERS = 4  # painted covers
MAG_X = (0.0, -1.0, 0.0)
MAG_Y = (0.0, 0.0, 1.0)
MAG_Z = (-1.0, 0.0, 0.0)
SLOT = (HW - T - 0.5, HD - T - 2.0 - MAG[0] / 2, T + 0.3 + MAG[1] / 2)
SHELL_GREY = 0.8  # as media's Shell: the colour wanted is tint * this


def slot(i):
    """Where a magazine's origin goes; 0 is at the right wall (+X), its front cover looking to -X."""
    return (SLOT[0] - PITCH * i, SLOT[1], SLOT[2])


def mag_point(i, x, y, z):
    o = slot(i)
    return tuple(o[k] + x * MAG_X[k] + y * MAG_Y[k] + z * MAG_Z[k] for k in range(3))


def cover(i, back=False):
    return (i * 3 + (2 if back else 0)) % COVERS


def side_top(u):
    """A side wall's height, u mm from the tall end."""
    return H if u <= FLAT else H - (H - LOW) * (u - FLAT) / (D - FLAT)


def low_top(u):
    return LOW


def columns(spec, total):
    """[(u0, u1, is a slot's)] across a wall."""
    edge, n, slot_w = spec
    bar = (total - 2 * edge - n * slot_w) / (n - 1)
    out, u = [(0.0, edge, False)], edge
    for i in range(n):
        out.append((u, u + slot_w, True))
        u += slot_w
        out.append((u, u + bar, False) if i < n - 1 else (u, total, False))
        u += bar
    return out


def panel(spec, total, top, kink=None):
    """A wall as seen from outside: (solid polygons of (u, v), slots as (u0, u1, bottom, top at u0, top at u1),
    the top edge's pieces as ((u, v), (u, v)))."""
    solids, slots, rims = [], [], []
    for u0, u1, is_slot in columns(spec, total):
        split = kink is not None and u0 < kink < u1
        assert not (split and is_slot)
        if split:
            rims += [((u0, top(u0)), (kink, top(kink))), ((kink, top(kink)), (u1, top(u1)))]
        else:
            rims.append(((u0, top(u0)), (u1, top(u1))))
        if not is_slot:
            solids.append([(u0, 0.0), (u1, 0.0), (u1, top(u1))] + ([(kink, top(kink))] if split else []) + [(u0, top(u0))])
            continue
        a = b = 0.0
        for r in range(ROWS):
            v0 = ROW0 + r * (ROW_H + BAND)
            tl, tr = min(v0 + ROW_H, top(u0) - TOP_EDGE), min(v0 + ROW_H, top(u1) - TOP_EDGE)
            if min(tl, tr) - v0 < MIN_SLOT:
                break
            solids.append([(u0, a), (u1, b), (u1, v0), (u0, v0)])
            slots.append((u0, u1, v0, tl, tr))
            a, b = tl, tr
        solids.append([(u0, a), (u1, b), (u1, top(u1)), (u0, top(u0))])
    return solids, slots, rims


def side_panel():
    return panel(SIDE, D, side_top, FLAT)


def low_panel():
    return panel(END, W, low_top)


# chart: (the two axes it is laid out along, what is added to each, its size, class)
CHARTS = {
    "side": ((1, 2), (HD, 0.0), (D, H), "wall"),  # the far shell's outside, slots painted
    "low": ((0, 2), (HW, 0.0), (W, LOW), "wall"),
    "tall": ((0, 2), (HW, 0.0), (W, H), "wall"),
    "far_in_side": ((1, 2), (HD, 0.0), (D, H), "far_in"),
    "far_in_low": ((0, 2), (HW, 0.0), (W, LOW), "far_in"),
    "in_side": ((1, 2), (HD, 0.0), (D, H), "in"),  # the inside, plain, with its occlusion
    "in_low": ((0, 2), (HW, 0.0), (W, LOW), "in"),
    "in_tall": ((0, 2), (HW, 0.0), (W, H), "in"),
    "floor": ((0, 1), (HW, HD), (W, D), "in"),
}
# mm per texel, before the atlas is made to fit
DENSITY = {"wall": 0.4, "far_in": 0.9, "in": 1.5, "cover": 0.9, "spine": 0.4, "flat": 2.0}
FLAT_CHART = (16.0, 16.0)
FLATS = ("plastic", "reveal")


def faces():
    out = {k: (*c[2], c[3]) for k, c in CHARTS.items()}
    for v in range(COVERS):
        out[f"cover{v}"] = (MAG[0], MAG[1], "cover")
    for i in range(CAPACITY):
        out[f"spine{i}"] = (MAG[2], MAG[1], "spine")
    out["pages"] = (MAG[2], MAG[1], "spine")
    for f in FLATS:
        out[f] = (*FLAT_CHART, "flat")
    return out


_cache = []


def pack():
    if not _cache:
        _cache.append(atlas.pack(faces(), DENSITY, ("flat",), SIZE))
    return _cache[0]


def spot(chart, p):
    """A point in mm to the chart's own two coordinates."""
    (i, j), (oi, oj), _, _ = CHARTS[chart]
    return p[i] + oi, p[j] + oj


if __name__ == "__main__":
    rects, s = pack()
    print("scale %.3f" % s)
    for k, r in rects.items():
        print(k, r.size(), round(r.mpp, 3))
    so, sl, _ = side_panel()
    print("side slots", len(sl), "low slots", len(low_panel()[1]))
    print("slots", slot(0), slot(CAPACITY - 1))
