"""Paint the desk's textures: python3 make_textures.py <workdir>
The wood is a solid texture: every board is cut from its own staves, so the
grain agrees between a face, its edges and its end grain."""

import math
import os
import sys
import zlib

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import layout as L

WORK = sys.argv[1]
N, SS = L.SIZE, 2
F = np.float32

EARLY, LATE = np.array((.825, .575, .215), F), np.array((.60, .32, .075), F)
RAW_EARLY, RAW_LATE = np.array((.88, .74, .52), F), np.array((.76, .56, .34), F)
HEART = np.array((1.0, .93, .82), F)
KNOT = np.array((.40, .19, .075), F)
PALE = np.array((.87, .74, .54), F)
PAPER = np.array((.86, .84, .78), F)
FILL = (.75, .55, .30)


def smooth(e0, e1, x):
    t = np.clip((x - e0) / (e1 - e0), 0, 1)
    return t * t * (3 - 2 * t)


def _hash(ix, iy, iz, seed):
    h = ix * np.uint32(374761393) + iy * np.uint32(668265263) + iz * np.uint32(2147483647) + np.uint32(seed * 144665 & 0xffffffff)
    h = (h ^ (h >> np.uint32(13))) * np.uint32(1274126177)
    h ^= h >> np.uint32(16)
    return (h & np.uint32(0xffffff)).astype(F) / F(0xffffff)


def noise(x, y=0.0, z=0.0, seed=0):
    """Value noise in 0..1."""
    x, y, z = np.broadcast_arrays(np.asarray(x, F), np.asarray(y, F), np.asarray(z, F))
    fl = [np.floor(v) for v in (x, y, z)]
    fr = [v - f for v, f in zip((x, y, z), fl)]
    fr = [f * f * (3 - 2 * f) for f in fr]
    i = [f.astype(np.int64).astype(np.uint32) for f in fl]
    one = np.uint32(1)
    flat = [bool(np.all(v == v.flat[0])) for v in (x, y, z)]

    def lerp(a, b, t):
        return a + (b - a) * t

    def cz(ix, iy):
        a = _hash(ix, iy, i[2], seed)
        return a if flat[2] else lerp(a, _hash(ix, iy, i[2] + one, seed), fr[2])

    def cy(ix):
        a = cz(ix, i[1])
        return a if flat[1] else lerp(a, cz(ix, i[1] + one), fr[1])

    return lerp(cy(i[0]), cy(i[0] + one), fr[0])


class Canvas:
    """A drawing in mm that is laid over a face."""

    def __init__(s, x0, y0, x1, y1, res=0.2):
        s.x0, s.y0, s.res = x0, y0, res
        s.im = Image.new("L", (int((x1 - x0) / res) + 1, int((y1 - y0) / res) + 1), 0)
        s.d = ImageDraw.Draw(s.im)

    def _p(s, pts):
        return [((x - s.x0) / s.res, (y - s.y0) / s.res) for x, y in pts]

    def line(s, pts, w, fill=255):
        s.d.line(s._p(pts), fill=fill, width=max(1, round(w / s.res)), joint="curve")

    def poly(s, pts, fill=255):
        s.d.polygon(s._p(pts), fill=fill)

    def disc(s, x, y, r, fill=255):
        s.d.ellipse(s._p([(x - r, y - r), (x + r, y + r)]), fill=fill)

    def blur(s, mm):
        s.im = s.im.filter(ImageFilter.GaussianBlur(mm / s.res))
        s.d = ImageDraw.Draw(s.im)

    def sample(s, X, Y):
        a = np.asarray(s.im, F) / 255
        i, j = np.floor((X - s.x0) / s.res).astype(np.int64), np.floor((Y - s.y0) / s.res).astype(np.int64)
        ok = (i >= 0) & (j >= 0) & (i < a.shape[1]) & (j < a.shape[0])
        return np.where(ok, a[np.clip(j, 0, a.shape[0] - 1), np.clip(i, 0, a.shape[1] - 1)], 0).astype(F)


# ------------------------------------------------------------------ wood

class Wood:
    def __init__(s, name, box, grain, kind):
        s.kind, s.seed = kind, zlib.crc32(name.encode())
        rng = np.random.default_rng(s.seed)
        g = "xyz".index(grain)
        o = [i for i in range(3) if i != g]
        ext = [box[2 * i + 1] - box[2 * i] for i in o]
        if ext[0] < ext[1]:
            o.reverse()
            ext.reverse()
        s.axes, s.lo = (g, o[0], o[1]), [box[0], box[2], box[4]]
        s.len, s.w, s.t = box[2 * g + 1] - box[2 * g], ext[0], ext[1]
        edges = [0.0]
        if s.w > 135:
            n = max(2, round(s.w / rng.uniform(78, 98)))
            ws = rng.uniform(.8, 1.2, n)
            edges = list(np.concatenate([[0], np.cumsum(ws / ws.sum() * s.w)]))[:-1]
        s.edges = np.array(edges, F)
        n = len(edges)
        wid = np.diff(np.append(s.edges, s.w))
        s.pc = (s.edges + wid / 2 + rng.uniform(-1.1, 1.1, n) * wid).astype(F)
        s.pt = (s.t / 2 + rng.choice((-1, 1), n) * (s.t / 2 + rng.uniform(14, 60, n))).astype(F)
        s.slope = (rng.choice((-1, 1), n) * rng.uniform(.012, .055, n)).astype(F)
        s.wc, s.wt = rng.uniform(3, 9, n).astype(F), rng.uniform(2, 7, n).astype(F)
        s.ring = rng.uniform(2.7, 4.6, n).astype(F)
        s.tone = rng.uniform(.90, 1.05, n).astype(F)
        s.hue = rng.uniform(-1, 1, n).astype(F)
        s.contrast = rng.uniform(.72, 1.0, n).astype(F)
        s.a0 = rng.uniform(0, 4000, n).astype(F)
        s.knots = []
        if kind in ("pine", "raw") and name != "knob":
            for _ in range(rng.poisson(s.len * s.w * 1e-6 * 17 + .3)):
                rad = float(np.clip(rng.lognormal(1.7, .5), 2.5, 14))
                a, c = rng.uniform(15, max(16, s.len - 15)), rng.uniform(0, s.w)
                k = int(np.searchsorted(s.edges, c, "right")) - 1
                c0, c1 = s.edges[k], s.edges[k] + wid[k]
                if c1 - c0 > 2 * rad + 8:
                    c = float(np.clip(c, c0 + rad + 3, c1 - rad - 3))
                s.knots.append((a, c, rad, k, rng.uniform(0, 6.28), rng.uniform(.75, 1.15)))

    def local(s, pos):
        return [pos[i] - s.lo[i] for i in s.axes]

    def paint(s, A, C, T, end=False):
        """Colour, height in mm and roughness at board coordinates in mm."""
        if s.kind.startswith("hardboard"):
            base = np.array((.34, .235, .15) if s.kind == "hardboard" else (.60, .47, .31), F)
            v = 1 + .10 * (noise(A / .9, C / .9, T / .9, s.seed) - .5) + .08 * (noise(A / 40, C / 40, T, s.seed + 1) - .5)
            return base * v[..., None], np.zeros_like(v), np.full_like(v, .62)
        sd = s.seed % 9973
        k = np.clip(np.searchsorted(s.edges, C, "right") - 1, 0, len(s.edges) - 1)
        aa = A + s.a0[k]
        pc = s.pc[k] + s.wc[k] * 2 * (noise(aa / 420, k * 7.3, seed=sd) - .5)
        pt = s.pt[k] + s.slope[k] * (A - s.len / 2) + s.wt[k] * 2 * (noise(aa / 500, k * 5.1 + 40, seed=sd + 1) - .5) + 34 * (noise(aa / 900, k * 9.1, seed=sd + 9) - .5)
        r = np.hypot(C - pc, T - pt)
        r += 1.6 * (noise(aa / 300, C / 14, T / 14, sd + 2) - .5) + .35 * (noise(aa / 45, C / 2, T / 2, sd + 3) - .5)
        hit = []
        for a0, c0, rad, ks, ph, st in s.knots:
            da, dc = A - a0, C - c0
            m = (np.abs(da) < 12 * rad) & (np.abs(dc) < 6 * rad) & (k == ks)
            if not m.any():
                continue
            ii, jj = np.nonzero(m.any(1))[0], np.nonzero(m.any(0))[0]
            sl = (slice(ii[0], ii[-1] + 1), slice(jj[0], jj[-1] + 1))
            da, dc, m = da[sl], dc[sl], m[sl]
            r[sl] += m * 1.7 * rad * np.exp(-((da / (3.4 * rad)) ** 2 + (dc / (1.5 * rad)) ** 2))
            hit.append((sl, da, dc, m, rad, ph, st))
        x = r / s.ring[k] + .7 * noise(r / 23, k * 3.7, seed=sd + 4)
        f = x - np.floor(x)
        late = np.clip(.07 * f + f ** 6 * smooth(1.0, .92, f) * 2.1, 0, 1)
        e, l = (RAW_EARLY, RAW_LATE) if s.kind == "raw" else (EARLY, LATE)
        col = e + (l - e) * (late * s.contrast[k])[..., None]
        heart = smooth(85, 20, r) * (.5 if s.kind == "raw" else 1)
        col = col * (1 - heart[..., None] * (1 - HEART))
        v = s.tone[k] * (1 + .07 * (noise(aa / 160, C / 45, T / 45, sd + 5) - .5))
        v = v * (1 + .07 * (noise(aa / 30, C / .7, T / .7, sd + 6) - .5)) * (1 + .09 * (noise(aa / 110, C / 2.6, T / 2.6, sd + 8) - .5))
        col = col * v[..., None] * (1 + s.hue[k][..., None] * np.array((.0, -.025, -.07), F))
        h = .014 * late
        rough = np.full_like(r, .62 if s.kind == "raw" else .30) + .05 * late
        if len(s.edges) > 1:
            e1 = np.append(s.edges, s.w)
            d = np.minimum(np.abs(C - e1[k]), np.abs(C - e1[k + 1]))
            d = np.where((k == 0) & (np.abs(C - e1[k]) <= d), 9, d)
            d = np.where((k == len(s.edges) - 1) & (np.abs(C - e1[k + 1]) <= d), 9, d)
            seam = smooth(.55, .1, d)
            col = col * (1 - .16 * seam[..., None])
            h = h - .02 * seam
        for sl, da, dc, m, rad, ph, st in hit:
            dk = np.hypot(da / 1.25, dc) * (1 + .05 * np.sin(2 * np.arctan2(dc, da) + ph) + .1 * (noise(da / (.8 * rad), dc / (.8 * rad), seed=int(ph * 100)) - .5))
            core = smooth(rad, rad * .72, dk) * m
            ringk = .5 + .5 * np.cos(dk / rad * 16 + ph)
            kc = KNOT * st * (.8 + .35 * ringk[..., None])
            halo = smooth(2.6 * rad, rad, dk) * m * .35
            c = col[sl]
            c = c + (l * .9 - c) * halo[..., None]
            c = c + (kc - c) * core[..., None]
            rim = np.exp(-((dk - rad * .92) / (.13 * rad + .35)) ** 2) * m
            col[sl] = c * (1 - .5 * rim[..., None])
            h[sl] -= .05 * core
            rough[sl] += .1 * core
        if end:
            pores = noise(A / .5, C / .5, T / .5, sd + 7)
            col = col * np.array((.80, .73, .64), F) * (.93 + .14 * pores[..., None])
            col = col - .08 * late[..., None]
            rough = rough + .22
        return col, h, rough


BOARD = {b[0]: b for b in L.BOARDS}
WOODS = {b[0]: Wood(b[0], b[2], b[3], b[6]) for b in L.BOARDS}
for kn in L.KNOBS:
    WOODS[kn[0]] = Wood("knob", (kn[2] - 19, kn[2] + 19, kn[3] - 26.5, kn[3], kn[4] - 19, kn[4] + 19), "x", "pine")
    WOODS[kn[0]].seed += kn[4].__hash__() % 1000


# ------------------------------------------------------------------ marks

def mix(col, to, a):
    return col + (np.asarray(to, F) - col) * a[..., None]


def strokes(cv, rng, pts, w, jitter=.4):
    pts = [(x + rng.normal(0, jitter), y + rng.normal(0, jitter)) for x, y in pts]
    cv.line(pts, w)


def top_marks(X, Y, col, h, rough):
    rng = np.random.default_rng(1984)
    hw, hd = L.TOP_W / 2, L.TOP_D / 2
    # worn lacquer where the arms rest, and along the front arris
    n = noise(X / 60, Y / 25, seed=11)
    wear = smooth(-285, -372, Y) * smooth(680, 380, np.abs(X)) * (.35 + .65 * n)
    wear = np.maximum(wear, .8 * smooth(-366, -374, Y) * (.4 + .6 * noise(X / 18, seed=12)))
    wear += .5 * smooth(.62, .8, noise(X / 110, Y / 70, seed=13)) * smooth(60, -200, Y)
    wear = np.clip(wear, 0, 1)
    col = mix(col, col * .55 + PALE * .47, .5 * wear)
    rough = rough + .26 * wear

    # scratches from things pushed across
    sc = Canvas(-hw, -hd, hw, hd, .25)
    for _ in range(90):
        x, y = rng.uniform(-hw, hw), rng.uniform(-hd, hd)
        a, n = rng.normal(0, .5) + rng.choice((0, 0, 1.57)), rng.uniform(15, 160)
        k = rng.normal(0, .0015)
        pts = [(x + t * math.cos(a + k * t), y + t * math.sin(a + k * t)) for t in np.linspace(0, n, 8)]
        sc.line(pts, .3, int(rng.uniform(70, 255)))
    s = sc.sample(X, Y)
    col = mix(col, col * .7 + PALE * .38, .5 * s)
    h = h - .012 * s
    rough = rough + .12 * s

    # dents
    for _ in range(110):
        x, y, r = rng.uniform(-hw, hw), rng.uniform(-hd, hd), rng.uniform(.8, 3.5)
        m = (np.abs(X - x) < 4 * r) & (np.abs(Y - y) < 4 * r)
        if m.any():
            g = np.exp(-((X[m] - x) ** 2 + (Y[m] - y) ** 2) / r ** 2)
            h[m] -= rng.uniform(.04, .16) * g
            col[m] *= (1 - .06 * g)[:, None]

    # ballpoint that ran off a sheet of paper lying right of the keyboard
    ink = Canvas(200, -360, 520, 0, .15)
    px, py = 452, -52
    for _ in range(16):
        y = rng.uniform(-330, py)
        strokes(ink, rng, [(px - 2, y), (px + rng.uniform(4, 22), y + rng.normal(0, 2.5))], .45)
    for _ in range(9):
        x = rng.uniform(250, px)
        strokes(ink, rng, [(x, py - 2), (x + rng.normal(2, 3), py + rng.uniform(4, 16))], .45)
    t = np.linspace(0, 1, 60)
    strokes(ink, rng, [(470 + 14 * u * math.cos(22 * u), -215 + 14 * u * math.sin(22 * u)) for u in t], .45, .1)
    # and a game left of it
    doodle = Canvas(-520, -330, -300, -120, .15)
    gx, gy, g = -430, -250, 15
    for i in (1, 2):
        strokes(doodle, rng, [(gx + i * g, gy - 2), (gx + i * g + 1, gy + 3 * g + 3)], .45, .6)
        strokes(doodle, rng, [(gx - 2, gy + i * g), (gx + 3 * g + 2, gy + i * g + 1)], .45, .6)
    for cx, cy in ((0, 0), (1, 1), (2, 0)):
        x, y = gx + (cx + .5) * g, gy + (cy + .5) * g
        strokes(doodle, rng, [(x - 4, y - 4), (x + 4, y + 4)], .45, .5)
        strokes(doodle, rng, [(x - 4, y + 4), (x + 4, y - 4)], .45, .5)
    for cx, cy in ((1, 0), (0, 2), (2, 2)):
        x, y = gx + (cx + .5) * g, gy + (cy + .5) * g
        strokes(doodle, rng, [(x + 4.5 * math.cos(u), y + 4.5 * math.sin(u)) for u in np.linspace(0, 6.6, 14)], .45, .25)
    for cv, c in ((ink, (.10, .13, .42)), (doodle, (.12, .12, .14))):
        cv.blur(.12)
        m = cv.sample(X, Y)
        col = mix(col, c, .8 * m)
        h = h - .03 * m
    # felt-tip dots that went through the paper
    for _ in range(14):
        x, y, r = rng.uniform(250, 440), rng.uniform(-320, -70), rng.uniform(.6, 1.6)
        m = smooth(r, r * .5, np.hypot(X - x, Y - y))
        col = mix(col, (.10, .09, .10) if rng.random() < .6 else (.62, .10, .10), .7 * m)

    # the ring of a glass, twice
    for cx, cy, r, a in ((572, -165, 33.5, 1.0), (590, -128, 33.5, .55)):
        d = np.hypot(X - cx, Y - cy)
        ang = np.arctan2(Y - cy, X - cx)
        m = smooth(2.0, .5, np.abs(d - r)) * (.25 + .75 * noise(ang * 2.2 + 9, cx, seed=14)) * a
        m += .12 * a * smooth(r, r - 6, d) * smooth(r - 30, r, d)
        col = mix(col, (.92, .87, .76), .34 * m)
        rough = rough + .22 * m

    # a striped sticker, one corner picked off
    cx, cy, w2, h2, rot = 598, 292, 32, 18, math.radians(-7)
    u = (X - cx) * math.cos(rot) + (Y - cy) * math.sin(rot)
    v = -(X - cx) * math.sin(rot) + (Y - cy) * math.cos(rot)
    box = np.maximum(np.abs(u) - w2 + 3, 0) ** 2 + np.maximum(np.abs(v) - h2 + 3, 0) ** 2
    inside = smooth(3.2 ** 2, 2.8 ** 2, box)
    torn = smooth(-2, 1.5, (u + w2) + (v + h2) - 17 + 5 * noise(u / 3, v / 3, seed=15))
    stripes = np.array(((.80, .12, .12), (.92, .48, .10), (.95, .82, .15), (.18, .58, .25), (.13, .30, .68), (.45, .18, .55)), F)
    band = np.clip(((h2 - 2.5 - v) / (2 * h2 - 5) * 6).astype(np.int64), 0, 5)
    art = stripes[band] * (.9 + .12 * noise(u / 1.5, v / 1.5, seed=16))[..., None]
    edge = (np.abs(u) > w2 - 2.5) | (np.abs(v) > h2 - 2.5)
    art = np.where(edge[..., None], np.array((.93, .92, .88), F), art)
    art = np.where(torn[..., None] > .5, art, PAPER * (.85 + .2 * noise(u / .8, v / .8, seed=17))[..., None])
    a = inside * np.maximum(torn, smooth(.35, .6, noise(u / 2.5, v / 2.5, seed=18)))
    col = mix(col, art, a)
    rough = np.where(a > .5, np.where(torn > .5, .42, .85), rough)
    h = h + .07 * a * torn
    return col, h, rough


def star_sticker(U, V, cx, cy, col, h, rough):
    d = np.hypot(U - cx, V - cy)
    if not (d < 20).any():
        return col, h, rough
    cv = Canvas(cx - 20, cy - 20, cx + 20, cy + 20, .1)
    pts = []
    for i in range(10):
        r, a = (12.5, 5.2)[i % 2], math.radians(90 + 12 + 36 * i)
        pts.append((cx + r * math.cos(a), cy + r * math.sin(a)))
    cv.poly(pts)
    cv.blur(.1)
    s = cv.sample(U, V)
    art = np.where(d[..., None] > 15.5, np.array((.93, .92, .88), F), np.array((.74, .11, .12), F))
    art = mix(art, (.96, .80, .14), s)
    scuff = smooth(.62, .8, noise(U / 5, V / 1.2, seed=31))
    art = mix(art, PAPER, .8 * scuff)
    a = smooth(17.2, 16.8, d)
    return mix(col, art * (.92 + .1 * noise(U / 2, V / 2, seed=32))[..., None], a), h + .07 * a, np.where(a > .5, .45 + .3 * scuff, rough)


def residue(U, V, cx, cy, w, hh, col, rough, seed):
    e = ((U - cx) / w) ** 2 + ((V - cy) / hh) ** 2
    a = smooth(1.0, .6, e) * smooth(.45, .55, .7 * noise(U / 9, V / 6, seed=seed) + .3 * noise(U / 2, V / 2, seed=seed + 1) + .3 * smooth(1, 0, e))
    return mix(col, PAPER * .97, .75 * a), np.where(a > .4, .85, rough)


def plug(U, V, cx, cy, col, h, rough, seed):
    d = np.hypot(U - cx, V - cy)
    if not (d < 7).any():
        return col, h, rough
    a = smooth(5.2, 4.8, d)
    rings = .5 + .5 * np.cos((U - cx + 3 * math.sin(seed)) * 2.2 + (V - cy) * .6 * math.cos(seed))
    c = np.array((.66, .43, .21), F) * (.85 + .2 * rings[..., None])
    col = mix(col, c, a)
    col = col * (1 - .55 * np.exp(-((d - 5.1) / .45) ** 2))[..., None]
    return col, h + .04 * a - .05 * np.exp(-((d - 5.1) / .5) ** 2), rough + .12 * a


def marks(name, face, pos, col, h, rough):
    X, Y, Z = pos
    b = BOARD[name]
    if b[6] != "pine":
        return col, h, rough
    if (name, face) == ("Top", "z+"):
        return top_marks(X, Y, col, h, rough)
    sd = zlib.crc32((name + face).encode()) % 9000
    if face[0] != "z":
        # knocks from feet and the vacuum cleaner
        u = X if face[0] == "y" else Y
        s = smooth(90, 10, Z) * smooth(.62, .85, noise(u / 9, Z / 5, seed=sd))
        col = mix(col, col * .6 + PALE * .42, .4 * s)
        rough = rough + .2 * s
        h = h - .04 * s
    if name[0] == "D" and name.endswith("_Front") and face == "y-":
        i = int(name[1]) - 1
        kx, kz = L.KNOBS[i][2], L.KNOBS[i][4]
        d = np.hypot(X - kx, Z - kz)
        grime = smooth(70, 12, d) * (.6 + .4 * noise(X / 14, Z / 14, seed=sd))
        col = col * (1 - .10 * grime[..., None])
        rough = rough + .10 * grime
        z0, z1 = L.DRAWERS[i]
        edge = smooth(z1 - 9, z1 - 1, Z) * (.4 + .6 * noise(X / 25, seed=sd + 1))
        col = mix(col, col * .6 + PALE * .42, .35 * edge)
        rough = rough + .15 * edge
        if i == 0:
            col, h, rough = star_sticker(X, Z, kx + 96, kz + 12, col, h, rough)
        if i == 1:
            col, rough = residue(X, Z, kx - 105, kz + 28, 24, 15, col, rough, 41)
        if i == 2:
            rng = np.random.default_rng(7)
            cv = Canvas(L.DRAWER_X[0] - 20, z0, L.DRAWER_X[1] + 20, z0 + 110, .25)
            for _ in range(14):
                x, z = rng.uniform(L.DRAWER_X[0], L.DRAWER_X[1]), rng.uniform(z0 + 4, z0 + 90)
                a, n = rng.normal(.3, .5), rng.uniform(15, 60)
                cv.line([(x, z), (x + n * math.cos(a), z + n * math.sin(a))], rng.uniform(.6, 2.2), int(rng.uniform(60, 200)))
            cv.blur(.5)
            s = cv.sample(X, Z)
            col = mix(col, (.16, .14, .13), .45 * s)
            rough = rough + .2 * s
    if name == "Side_Left" and face == "x-":
        rng = np.random.default_rng(8)
        cv = Canvas(-350, 380, 350, 690, .25)
        for _ in range(26):
            y, z = rng.uniform(-340, -60), rng.normal(600, 35)
            n = rng.uniform(15, 90)
            cv.line([(y, z), (y + n, z + rng.normal(0, 4))], .4, int(rng.uniform(80, 255)))
        s = cv.sample(Y, Z)
        col = mix(col, col * .65 + PALE * .4, .5 * s)
        rough = rough + .15 * s
        h = h - .015 * s
    if name == "Side_Right" and face == "x+":
        col, rough = residue(Y, Z, -150, 560, 30, 19, col, rough, 43)
    if name == "Leg_Front":
        if face == "y-":
            cx = (b[2][0] + b[2][1]) / 2
            for z in (652, 187.5):
                col, h, rough = plug(X, Z, cx, z, col, h, rough, z)
        if face == "x-":
            col, h, rough = plug(Y, Z, L.FRONT + 22, 664, col, h, rough, 3.0)
    if name == "Leg_Back" and face == "x-":
        col, h, rough = plug(Y, Z, -L.FRONT - 22, 659, col, h, rough, 5.0)
    return col, h, rough


# ------------------------------------------------------------------ atlas

def grid(r):
    w, h = r.size()
    c = r.x + (np.arange(w * SS, dtype=F) + .5) / SS
    rw = r.y + (np.arange(h * SS, dtype=F) + .5) / SS
    C, R = np.meshgrid(c, rw)
    return r.mm(C, R)


def round_depth(d, rad):
    d = np.clip(d, 0, rad)
    return rad - np.sqrt(np.maximum(rad * rad - (rad - d) ** 2, 0))


def paint_board(name, face, r):
    _, _, box, grain, bevel, _, kind, cls = BOARD[name]
    p, q = grid(r)
    i, j = L.AXES[face[0]]
    k = "xyz".index(face[0])
    pos = [None] * 3
    pos[i], pos[j] = box[2 * i] + p, box[2 * j] + q
    edge = np.minimum(np.minimum(p, r.P - p), np.minimum(q, r.Q - q))
    depth = 0
    if bevel:
        depth = round_depth(np.minimum(p, r.P - p), bevel) + round_depth(np.minimum(q, r.Q - q), bevel)
    pos[k] = (box[2 * k + 1] - depth) if face[1] == "+" else (box[2 * k] + depth)
    pos = [np.broadcast_to(np.asarray(v, F), p.shape) for v in pos]
    w = WOODS[name]
    col, h, rough = w.paint(*w.local(pos), end=face[0] == grain)
    if kind == "pine":
        if r.mpp > 2.6 or (name, face) == ("Top", "z-"):
            # thinly lacquered where nobody looks
            col = col * .9 + PALE * .1
            rough = rough + .2
        else:
            arris = smooth(bevel + 1.2, bevel * .3, edge) * (.5 + .5 * noise(p / 12, q / 12, seed=w.seed % 777))
            col = mix(col, col * .6 + PALE * .43, .3 * arris)
            rough = rough + .1 * arris
        rough = rough + .07 * (noise(pos[0] / 70, pos[1] / 70, pos[2] / 70, 5) - .5)
    col, h, rough = marks(name, face, pos, np.array(col), np.array(h), np.array(rough))
    return col, h, rough


def paint_knob(kn, face, r):
    name, _, kx, ky, kz = kn
    p, q = grid(r)
    prof = np.array(L.KNOB, F)
    R = L.KNOB_RIM
    if face == "disc":
        x, z = p - L.STRIP_R - 1, q - L.STRIP_R - 1
        rho = np.hypot(x, z)
        hgt = np.interp(rho, prof[R:, 0][::-1], prof[R:, 1][::-1])
    else:
        arc = np.array(L.knob_arc()[:R + 1], F)
        rad, hgt = np.interp(q, arc, prof[:R + 1, 0]), np.interp(q, arc, prof[:R + 1, 1])
        th = p / L.STRIP_R
        x, z = rad * np.cos(th), rad * np.sin(th)
        rho = rad
    w = WOODS[name]
    col, h, rough = w.paint(*w.local([kx + x, ky - hgt + np.zeros_like(x), kz + z]))
    col = col * np.array((.84, .72, .60), F)
    wear = smooth(10, 26.5, hgt) * (.5 + .5 * noise(x / 4, z / 4, seed=w.seed % 99))
    col = mix(col, col * .6 + PALE * .42, .3 * wear)
    return col, h, rough + .18 * wear


def half(a):
    return (a[::2, ::2] + a[1::2, ::2] + a[::2, 1::2] + a[1::2, 1::2]) / 4


def main():
    rects, scale = L.pack()
    M = N * SS
    col = np.empty((M, M, 3), F)
    col[:] = FILL
    H, rough, mpp = np.zeros((M, M), F), np.full((M, M), .45, F), np.ones((M, M), F)
    cover = np.zeros((M, M), bool)
    knobs = {k[0]: k for k in L.KNOBS}
    for (name, face), r in rects.items():
        w, h = r.size()
        sl = (slice(r.y * SS, (r.y + h) * SS), slice(r.x * SS, (r.x + w) * SS))
        c, hh, ro = paint_knob(knobs[name], face, r) if name in knobs else paint_board(name, face, r)
        col[sl], H[sl], rough[sl], mpp[sl], cover[sl] = c, hh, ro, r.mpp / SS, True
    gx = (np.roll(H, -1, 1) - np.roll(H, 1, 1)) / (2 * mpp)
    gy = (np.roll(H, -1, 0) - np.roll(H, 1, 0)) / (2 * mpp)
    nm = np.stack([-gx, gy, np.ones_like(H)], -1)
    nm[~cover] = (0, 0, 1)
    nm = half(nm / np.linalg.norm(nm, axis=-1, keepdims=True))
    nm /= np.linalg.norm(nm, axis=-1, keepdims=True)

    ao = np.load(os.path.join(WORK, "ao.npy"))[::-1]
    ao = np.where(half(cover.astype(F)) > 0, np.clip(ao, 0, 1), 1).astype(F)
    C = half(col) * (np.maximum(ao, .02) ** .3)[..., None]
    orm = np.stack([ao, half(rough), np.zeros_like(ao)], -1)
    out = os.path.join(HERE, "textures")
    os.makedirs(out, exist_ok=True)
    sv = lambda a, n: Image.fromarray((np.clip(a, 0, 1) * 255 + .5).astype(np.uint8)).save(os.path.join(out, n), optimize=True)
    sv(C, "desk_basecolor.png")
    sv(orm, "desk_orm.png")
    sv(nm * .5 + .5, "desk_normal.png")
    print("atlas scale %.3f, covered %.0f%%" % (scale, 100 * cover.mean()))


main()
