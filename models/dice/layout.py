"""The six dice in mm: sizes, colours, numbering, where each numeral is on its
face, the rounded mesh and the texture atlas. Pure Python, read by Blender and
by the painter. A die's own frame has it resting on a face: Z up, the origin on
the table under its centre."""

import math
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, ".."))
import atlas

SIZE = 2048
DICE = ("D4", "D6", "D8", "D10", "D12", "D20")
PITCH = 30.0  # centre to centre along X, the row centred on the origin
HIGH_Y = 45.0  # the High row stands this far behind in the blend

# sRGB, one line a die.
COLORS = {
    "D4": (24, 132, 62),
    "D6": (196, 26, 32),
    "D8": (22, 84, 190),
    "D10": (112, 40, 160),
    "D12": (22, 22, 26),
    "D20": (232, 84, 18),
}
WHITE = (244, 244, 238)

# Sizes of a 16 mm set, over the rounded body.
D4_EDGE = 18.0  # along an edge
D6_FLATS = 16.0  # face to face
D8_FLATS = 15.0
D10_WIDTH, D10_LENGTH = 16.0, 21.0  # across the ring, tip to tip
D12_FLATS = 18.0
D20_FLATS = 20.0

RADIUS = {"D4": 1.0, "D6": 0.9, "D8": 0.8, "D10": 0.8, "D12": 0.8, "D20": 0.8}  # of edges and corners
SEGMENTS = {"D4": 6, "D6": 4, "D8": 4, "D10": 4, "D12": 3, "D20": 3}  # across an edge, Low
RINGS = {"D4": 2}  # rings of a corner's patch where not one, Low
HIGH_SEGMENTS, HIGH_RINGS = 12, 6
BUDGET, BUDGET_ALL, LEAST_ALL = 500, 2400, 900

FONT = "/usr/share/fonts/liberation/LiberationSans-Bold.ttf"
CAP = 1409 / 2048  # the height of a flat-topped digit (1, 4, 7) over the font's em: a numeral's `h`
DEPTH = 0.4  # of the engraving
WALL = 0.14  # mm, how soft the recess wall is in the height field
# Digit height: one digit, two digits; and the squeeze of two digits across.
DIGIT = {"D4": (3.5, 0), "D6": (8.0, 0), "D8": (5.6, 0), "D10": (5.4, 0), "D12": (5.2, 4.6), "D20": (4.0, 3.5)}
SQUEEZE = 0.9
MARKED = {"D10": (6, 9), "D12": (6, 9), "D20": (6, 9)}  # underlined
BAR = (0.62, 0.13, 0.14)  # the underline: width over the digit's height, thickness, gap
D4_OUT = 0.44  # a d4's numerals stand this share of the way from the middle to their corner
DOWN = {"D4": 4, "D6": 1, "D8": 1, "D10": 9, "D12": 1, "D20": 1}  # rests on this face (d4: under this corner)
SUM = {"D6": 7, "D8": 9, "D10": 9, "D12": 13, "D20": 21}

D10_EVEN = (0, 8, 2, 6, 4)  # round one pole; the odd ones are opposite
D12_ROUND_12 = (7, 9, 11, 10, 8)  # clockwise round the 12
D20_NEXT = {1: (7, 13, 19), 2: (12, 18, 20), 3: (16, 17, 19), 4: (11, 14, 18), 5: (13, 15, 18), 6: (9, 14, 16),
            7: (1, 15, 17), 8: (10, 16, 20), 9: (6, 11, 19), 10: (8, 12, 17), 11: (4, 9, 13), 12: (2, 10, 15),
            13: (1, 5, 11), 14: (4, 6, 20), 15: (5, 7, 12), 16: (3, 6, 8), 17: (3, 7, 10), 18: (2, 4, 5),
            19: (1, 3, 9), 20: (2, 8, 14)}
D20_ROUND_20 = (2, 14, 8)  # clockwise round the 20

MARGIN = 0.5  # mm of body colour round a face's chart
DENSITY = {"face": 0.05, "plain": 0.25}  # mm per texel before the packer's scale
PLAIN = 16.0  # a die's swatch for its rounded edges
PLAIN_SPREAD = 0.2  # mm of swatch per mm of die


def add(a, b): return (a[0] + b[0], a[1] + b[1], a[2] + b[2])
def sub(a, b): return (a[0] - b[0], a[1] - b[1], a[2] - b[2])
def mul(a, s): return (a[0] * s, a[1] * s, a[2] * s)
def dot(a, b): return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
def cross(a, b): return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])
def length(a): return math.sqrt(dot(a, a))
def unit(a): return mul(a, 1 / length(a))
def rot(R, a): return (dot(R[0], a), dot(R[1], a), dot(R[2], a))


def slerp(a, b, t):
    w = math.acos(max(-1.0, min(1.0, dot(a, b))))
    if w < 1e-9:
        return a
    return unit(add(mul(a, math.sin((1 - t) * w)), mul(b, math.sin(t * w))))


def frame(n, up):
    """Right and up on a face for whoever looks at it from outside."""
    v = unit(sub(up, mul(n, dot(up, n))))
    return cross(v, n), v


def around(n, ref=None):
    """A key that sorts directions anticlockwise round n, seen from outside."""
    u, v = frame(n, ref or ((1, 0, 0) if abs(n[0]) < 0.9 else (0, 1, 0)))
    return lambda p: math.atan2(dot(p, v), dot(p, u)) % (2 * math.pi)


def _hull(V):
    """[(normal, vertex indices anticlockwise)] of a convex solid round the origin."""
    found = {}
    n = len(V)
    for a in range(n):
        for b in range(a + 1, n):
            for c in range(b + 1, n):
                nrm = cross(sub(V[b], V[a]), sub(V[c], V[a]))
                if length(nrm) < 1e-9:
                    continue
                nrm = unit(nrm)
                if dot(nrm, V[a]) < 0:
                    nrm = mul(nrm, -1)
                d = [dot(nrm, sub(p, V[a])) for p in V]
                if max(d) > 1e-7:
                    continue
                found[tuple(i for i, x in enumerate(d) if abs(x) < 1e-7)] = nrm
    out = []
    for on in sorted(found):
        nrm = found[on]
        c = mul((sum(V[i][0] for i in on), sum(V[i][1] for i in on), sum(V[i][2] for i in on)), 1 / len(on))
        key = around(nrm)
        out.append((nrm, sorted(on, key=lambda i: key(sub(V[i], c)))))
    return out


def _solid(name):
    """The sharp solid inside the rounding, round the origin: its corners."""
    r = RADIUS[name]
    f = (1 + math.sqrt(5)) / 2
    if name == "D4":
        s = (D4_EDGE - 2 * r) / (2 * math.sqrt(2))
        return [(s, s, s), (s, -s, -s), (-s, s, -s), (-s, -s, s)], None
    if name == "D10":
        R, H = D10_WIDTH / 2 - r, D10_LENGTH / 2 - r
        h = H * (1 - math.cos(math.pi / 5)) / (1 + math.cos(math.pi / 5))
        V = [(0, 0, H), (0, 0, -H)]
        V += [(R * math.cos(k * math.pi / 5), R * math.sin(k * math.pi / 5), h if k % 2 == 0 else -h) for k in range(10)]
        return V, None
    if name == "D6":
        V, flats = [(x, y, z) for x in (-1, 1) for y in (-1, 1) for z in (-1, 1)], D6_FLATS
    elif name == "D8":
        V, flats = [mul(a, s) for a in ((1, 0, 0), (0, 1, 0), (0, 0, 1)) for s in (1, -1)], D8_FLATS
    elif name == "D12":
        V = [(x, y, z) for x in (-1, 1) for y in (-1, 1) for z in (-1, 1)]
        for a in (-1 / f, 1 / f):
            for b in (-f, f):
                V += [(0, a, b), (a, b, 0), (b, 0, a)]
        flats = D12_FLATS
    else:
        V = []
        for a in (-1, 1):
            for b in (-f, f):
                V += [(0, a, b), (a, b, 0), (b, 0, a)]
        flats = D20_FLATS
    return V, flats / 2 - r


def _opposite(F, i):
    return next(j for j, (n, _) in enumerate(F) if dot(n, F[i][0]) < -0.999)


def _number(name, V, F):
    """The number of each face; for the d4 the number of each corner."""
    if name == "D4":
        return [1, 2, 3, 4]
    N = [None] * len(F)
    if name == "D6":
        want = {(0, 0, -1): 1, (0, 0, 1): 6, (0, -1, 0): 2, (0, 1, 0): 5, (-1, 0, 0): 3, (1, 0, 0): 4}
        return [want[tuple(round(c) for c in n)] for n, _ in F]
    if name == "D8":
        top = {(1, 1): 8, (-1, 1): 2, (-1, -1): 5, (1, -1): 3}
        for i, (n, _) in enumerate(F):
            k = top[(1 if n[0] * n[2] > 0 else -1, 1 if n[1] * n[2] > 0 else -1)]
            N[i] = k if n[2] > 0 else 9 - k
        return N
    if name == "D10":
        key = around((0, 0, 1))
        upper = sorted((i for i, (n, _) in enumerate(F) if n[2] > 0), key=lambda i: key(F[i][0]))
        for i, k in zip(upper, D10_EVEN):
            N[i], N[_opposite(F, i)] = k, 9 - k
        return N
    next_to = [[j for j in range(len(F)) if j != i and len(set(F[i][1]) & set(F[j][1])) == 2] for i in range(len(F))]
    if name == "D12":
        key = around(F[0][0])
        ring = sorted(next_to[0], key=lambda j: -key(F[j][0]))
        N[0], N[_opposite(F, 0)] = 12, 1
        for j, k in zip(ring, D12_ROUND_12):
            N[j], N[_opposite(F, j)] = k, 13 - k
        return N
    key = around(F[0][0])
    ring = sorted(next_to[0], key=lambda j: -key(F[j][0]))
    where = {20: 0}
    where.update(zip(D20_ROUND_20, ring))

    def search():
        if len(where) == 20:
            return True
        k = next(k for k in D20_NEXT if k not in where and any(m in where for m in D20_NEXT[k]))
        m = next(m for m in D20_NEXT[k] if m in where)
        for j in next_to[where[m]]:
            if j in where.values():
                continue
            if all(where[q] in next_to[j] for q in D20_NEXT[k] if q in where):
                where[k] = j
                if search():
                    return True
                del where[k]
        return False

    assert search(), "no d20 with these neighbours"
    for k, j in where.items():
        N[j] = k
    return N


class Die:
    pass


_dice = {}


def die(name):
    """The die at rest: `V` the inner solid's corners, `faces` a dict each."""
    if name in _dice:
        return _dice[name]
    r = RADIUS[name]
    V, inner = _solid(name)
    F = _hull(V)
    if inner:
        s = inner / dot(F[0][0], V[F[0][1][0]])
        V = [mul(p, s) for p in V]
    N = _number(name, V, F)
    if name == "D4":
        down = next(i for i, (_, on) in enumerate(F) if DOWN[name] - 1 not in on)
    else:
        down = N.index(DOWN[name])
    rho = dot(F[down][0], V[F[down][1][0]]) + r
    z = mul(F[down][0], -1)
    x = frame(z, (1, 0, 0) if abs(z[0]) < 0.9 else (0, 1, 0))[0]
    R = (x, cross(z, x), z)

    def turn(R):
        return [rot(R, p) for p in V], [(rot(R, n), on) for n, on in F]

    def ups(V, F):
        out = []
        for n, on in F:
            c = mul((sum(V[i][0] for i in on), sum(V[i][1] for i in on), sum(V[i][2] for i in on)), 1 / len(on))
            to = [unit(sub(V[i], c)) for i in on]
            if name == "D4":
                cand = to[:1]
            elif name == "D6":
                cand = [unit(add(a, b)) for a, b in zip(to, to[1:] + to[:1])]
            elif name == "D10":
                cand = [to[k] for k, i in enumerate(on) if sum(i in g for _, g in F) == 5]
            elif name == "D12":
                cand = to + [mul(a, -1) for a in to]
            else:
                cand = to
            out.append(max(cand, key=lambda a: a[2] + 0.01 * a[1] + 0.0001 * a[0]))
        return out

    V1, F1 = turn(R)
    if name == "D4":
        side = next(n for n, _ in F1 if n[2] > -0.9)
        a = math.atan2(side[1], side[0])
        yaw = -math.pi / 2 - a
    else:
        top = next(i for i, (n, _) in enumerate(F1) if n[2] > 0.999)
        v = ups(V1, F1)[top]
        yaw = math.pi / 2 - math.atan2(v[1], v[0])
    c, s = math.cos(yaw), math.sin(yaw)
    R = tuple(rot(((c, -s, 0), (s, c, 0), (0, 0, 1)), col) for col in zip(*R))
    R = tuple(zip(*R))
    V, F = turn(R)
    V = [add(p, (0, 0, rho)) for p in V]
    d = Die()
    d.name, d.r, d.rho, d.V, d.faces = name, r, rho, V, []
    d.centre = (0, 0, rho)
    for i, ((n, on), up) in enumerate(zip(F, ups(V, F))):
        poly = [add(V[k], mul(n, r)) for k in on]
        c = mul((sum(p[0] for p in poly), sum(p[1] for p in poly), sum(p[2] for p in poly)), 1 / len(poly))
        u, v = frame(n, up)
        flat = [(dot(sub(p, c), u), dot(sub(p, c), v)) for p in poly]
        f = dict(n=n, on=on, c=c, u=u, v=v, poly=poly, flat=flat)
        f["box"] = (min(p[0] for p in flat) - MARGIN, min(p[1] for p in flat) - MARGIN,
                    max(p[0] for p in flat) + MARGIN, max(p[1] for p in flat) + MARGIN)
        h1, h2 = DIGIT[name]
        if name == "D4":
            f["number"] = tuple(N[k] for k in on)
            f["numerals"] = []
            for k, p in zip(on, flat):
                a = math.atan2(-p[0], p[1])
                f["numerals"].append(numeral(str(N[k]), p[0] * D4_OUT, p[1] * D4_OUT, math.degrees(a), h1, False))
        else:
            k = N[i]
            f["number"] = k
            f["numerals"] = [numeral(str(k), 0.0, 0.0, 0.0, h2 if k > 9 else h1, k in MARKED.get(name, ()))]
        d.faces.append(f)
    _dice[name] = d
    return d


def numeral(text, x, y, angle, h, marked):
    """One numeral: the middle of its digits' ink at (x, y) on the face, turned
    `angle` degrees anticlockwise, digits `h` high and squeezed to `sx` across;
    `bar` is the underline's box about that middle before the turn, or None."""
    bar = None
    if marked:
        w, t, gap = BAR[0] * h, BAR[1] * h, BAR[2] * h
        lift = (gap + t) / 2
        a = math.radians(angle)
        x, y = x - math.sin(a) * lift, y + math.cos(a) * lift
        bar = (-w / 2, -h / 2 - gap - t, w / 2, -h / 2 - gap)
    return dict(text=text, x=x, y=y, angle=angle, h=h, sx=SQUEEZE if len(text) > 1 else 1.0, bar=bar)


def opposite(d, i):
    return next(j for j, f in enumerate(d.faces) if dot(f["n"], d.faces[i]["n"]) < -0.999)


def mesh(name, seg, rings=1):
    """The rounded die: ([(point, normal)], [(indices, face index or None)]).
    Flat faces first, then a strip an edge and a patch a corner."""
    d = die(name)
    V, r = d.V, d.r
    verts, index, polys = [], {}, []

    def vert(i, n):
        key = (i, round(n[0], 5) + 0.0, round(n[1], 5) + 0.0, round(n[2], 5) + 0.0)
        if key not in index:
            index[key] = len(verts)
            verts.append((add(V[i], mul(n, r)), n))
        return index[key]

    def poly(ids, fi=None):
        ids = [a for k, a in enumerate(ids) if a != ids[k - 1]]
        if len(ids) < 3:
            return
        p = [verts[a][0] for a in ids]
        nrm = cross(sub(p[1], p[0]), sub(p[2], p[0]))
        out = add(add(verts[ids[0]][1], verts[ids[1]][1]), verts[ids[2]][1])
        polys.append((ids if dot(nrm, out) > 0 else ids[::-1], fi))

    for fi, f in enumerate(d.faces):
        poly([vert(k, f["n"]) for k in f["on"]], fi)
    edges = {}
    for fi, f in enumerate(d.faces):
        on = f["on"]
        for a, b in zip(on, on[1:] + on[:1]):
            edges.setdefault((min(a, b), max(a, b)), []).append(fi)
    for (a, b), (f, g) in sorted(edges.items()):
        nf, ng = d.faces[f]["n"], d.faces[g]["n"]
        for t in range(seg):
            n0, n1 = slerp(nf, ng, t / seg), slerp(nf, ng, (t + 1) / seg)
            poly([vert(a, n0), vert(b, n0), vert(b, n1), vert(a, n1)])
    for i in range(len(V)):
        out = unit(sub(V[i], d.centre))
        key = around(out)
        fs = sorted((fi for fi, f in enumerate(d.faces) if i in f["on"]), key=lambda fi: key(d.faces[fi]["n"]))
        mid = unit((sum(d.faces[fi]["n"][0] for fi in fs), sum(d.faces[fi]["n"][1] for fi in fs), sum(d.faces[fi]["n"][2] for fi in fs)))
        rim = []
        for f, g in zip(fs, fs[1:] + fs[:1]):
            rim += [slerp(d.faces[f]["n"], d.faces[g]["n"], t / seg) for t in range(seg)]
        for a, b in zip(rim, rim[1:] + rim[:1]):
            for q in range(rings):
                a0, b0 = slerp(mid, a, q / rings), slerp(mid, b, q / rings)
                a1, b1 = slerp(mid, a, (q + 1) / rings), slerp(mid, b, (q + 1) / rings)
                poly([vert(i, a0), vert(i, a1), vert(i, b1), vert(i, b0)])
    return verts, polys


def faces():
    out = {}
    for name in DICE:
        for i, f in enumerate(die(name).faces):
            x0, y0, x1, y1 = f["box"]
            out[name, i] = (x1 - x0, y1 - y0, "face")
        out[name, "plain"] = (PLAIN, PLAIN, "plain")
    return out


_cache = []


def pack():
    if not _cache:
        _cache.append(atlas.pack(faces(), DENSITY, ("plain",), SIZE))
    return _cache[0]


def place(name):
    """Where a die's node is in the file, in mm."""
    return ((DICE.index(name) - (len(DICE) - 1) / 2) * PITCH, 0.0, 0.0)


if __name__ == "__main__":
    rects, s = pack()
    print("face texels per mm %.1f" % (1 / (DENSITY["face"] * s)))
    for name in DICE:
        d = die(name)
        v, p = mesh(name, SEGMENTS[name], RINGS.get(name, 1))
        tris = sum(len(ids) - 2 for ids, _ in p)
        pts = [q for q, _ in v]
        size = [max(q[k] for q in pts) - min(q[k] for q in pts) for k in range(3)]
        print(name, "tris", tris, "size %.2f %.2f %.2f" % tuple(size), "faces", [f["number"] for f in d.faces])
        if name in SUM:
            assert all(f["number"] + d.faces[opposite(d, i)]["number"] == SUM[name] for i, f in enumerate(d.faces))
