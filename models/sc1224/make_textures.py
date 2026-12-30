"""Paint the SC1224 atlas from the triangles and occlusion build_sc1224.py dumped.
  python3 make_textures.py <workdir>"""

import os
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

sys.dont_write_bytecode = True
import layout as L

HERE = os.path.dirname(os.path.abspath(__file__))
WORK = sys.argv[1]
FONTS = "/usr/share/fonts/"
SANS, SANS_BOLD, BLACK, MEDIUM, SERIF = (FONTS + f for f in (
    "liberation/LiberationSans-Regular.ttf", "liberation/LiberationSans-Bold.ttf", "noto/NotoSans-Black.ttf", "noto/NotoSans-Medium.ttf", "liberation/LiberationSerif-Bold.ttf"))
SIZE = 4096
srgb = lambda *c: np.array(c, np.float32) / 255

CASE, DARK = srgb(186, 187, 181), srgb(17, 16, 15)
PLATE, BADGE, BLUE, WHITE, CREAM = srgb(158, 166, 152), srgb(180, 179, 165), srgb(16, 64, 182), srgb(236, 236, 232), srgb(224, 216, 192)
PAL = dict(
    rim=(srgb(13, 13, 13), .45, 0), black=(srgb(20, 20, 21), .45, 0), metal=(srgb(190, 160, 90), .35, .8), knob=(CREAM, .5, 0),
    led=(srgb(40, 150, 70), .15, 0), foot=(srgb(30, 30, 30), .8, 0), dark=(DARK, .9, 0))


def step(e0, e1, x):
    t = np.clip((x - e0) / (e1 - e0), 0, 1)
    return t * t * (3 - 2 * t)


def line(d, w, soft=.12):
    """1 within w / 2 of 0."""
    return 1 - step(w / 2 - soft, w / 2 + soft, np.abs(d))


def mix(c, to, v):
    return c * (1 - v[:, None]) + to * v[:, None]


# ---------------------------------------------------------------- decals

class Canvas:
    """A mask addressed in mm, y up, with D pixels in each."""

    def __init__(s, x0, x1, y0, y1, D=32):
        s.b, s.D = (x0, x1, y0, y1), D
        s.im = Image.new("L", (int((x1 - x0) * D), int((y1 - y0) * D)), 0)
        s.d = ImageDraw.Draw(s.im)

    def p(s, x, y):
        return ((x - s.b[0]) * s.D, (s.b[3] - y) * s.D)

    def text(s, t, x, y, cap, font=SANS, width=None, bold=0.0, anchor="m"):
        """Capitals cap mm high, y is their middle; stretched to a width."""
        f = ImageFont.truetype(font, 400)
        b = f.getbbox("H")
        l, _, r, _ = f.getbbox(t)
        k = cap * s.D / (b[3] - b[1])
        tmp = Image.new("L", (r - l + 40, 640), 0)
        ImageDraw.Draw(tmp).text((20 - l, 320 - (b[1] + b[3]) / 2), t, font=f, fill=255, stroke_width=round(bold * s.D / k))
        w = (r - l + 40) * k if width is None else width * s.D * (r - l + 40) / (r - l)
        tmp = tmp.resize((max(1, round(w)), max(1, round(640 * k))), Image.LANCZOS)
        px, py = s.p(x, y)
        px -= {"m": tmp.width / 2, "l": 20 * k, "r": tmp.width - 20 * k}[anchor]
        s.im.paste(255, (round(px), round(py - tmp.height / 2)), tmp)

    def poly(s, pts, fill=255):
        s.d.polygon([s.p(*q) for q in pts], fill=fill)

    def line(s, pts, w, fill=255):
        s.d.line([s.p(*q) for q in pts], fill=fill, width=max(1, round(w * s.D)), joint="curve")

    def disc(s, x, y, r, fill=255):
        a, b = s.p(x, y)
        r *= s.D
        s.d.ellipse((a - r, b - r, a + r, b + r), fill=fill)

    def ring(s, x, y, r, w):
        a, b = s.p(x, y)
        r *= s.D
        s.d.ellipse((a - r, b - r, a + r, b + r), outline=255, width=max(1, round(w * s.D)))

    def rrect(s, x0, x1, y0, y1, r, w=None):
        a, b = s.p(x0, y1), s.p(x1, y0)
        kw = dict(fill=255) if w is None else dict(outline=255, width=max(1, round(w * s.D)))
        s.d.rounded_rectangle((*a, *b), r * s.D, **kw)

    def at(s, x, y, blur=0.0):
        im = s.im.filter(ImageFilter.GaussianBlur(blur * s.D)) if blur else s.im
        a = np.asarray(im, np.float32) / 255
        u = (x - s.b[0]) * s.D - .5
        v = (s.b[3] - y) * s.D - .5
        out = (u < 0) | (v < 0) | (u > a.shape[1] - 1.01) | (v > a.shape[0] - 1.01)
        u, v = np.clip(u, 0, a.shape[1] - 1.01), np.clip(v, 0, a.shape[0] - 1.01)
        iu, iv = u.astype(int), v.astype(int)
        fu, fv = u - iu, v - iv
        r = (a[iv, iu] * (1 - fu) + a[iv, iu + 1] * fu) * (1 - fv) + (a[iv + 1, iu] * (1 - fu) + a[iv + 1, iu + 1] * fu) * fv
        return np.where(out, 0, r).astype(np.float32)



# ---------------------------------------------------------------- decals

def fuji(c, x, y, h):
    """The Atari mark, h mm high, its middle at x and its foot at y."""
    n = 24
    c.poly([(x - .0625 * h, y), (x + .0625 * h, y), (x + .0625 * h, y + h), (x - .0625 * h, y + h)])
    for s in (1, -1):
        inner, outer = [], []
        for i in range(n + 1):
            t = i / n
            off = .232 * h * (1 - t) ** 3.2
            inner.append((x + s * (.098 * h + off), y + h * t))
            outer.append((x + s * (.227 * h + off * 1.78), y + h * t))
        c.poly(inner + outer[::-1])


def badge_decals():
    """White and blue masks over the badge in (x, z)."""
    x0, x1, z0, z1, _ = L.BADGE
    white, blue = (Canvas(x0 - 1, x1 + 1, z0 - 1, z1 + 1, 48) for _ in range(2))
    zm, cap = (z0 + z1) / 2, 7.9
    fuji(white, x0 + 12.7, zm - cap / 2, cap)
    blue.text("ATARI", x0 + 19.6, zm, cap, BLACK, 25.5, anchor="l")
    white.text("SC", x0 + 79.9, zm, cap, BLACK, 13.6, .3, anchor="l")
    white.text("1224", x0 + 93.9, zm, cap, MEDIUM, 17.1, .1, anchor="l")
    return white, blue


def plate_decals():
    """What is printed and what is stamped on the rating plate, in (-x, z)."""
    x0, x1, z0, z1 = L.PLATE[0], L.PLATE[1], 95.0, 154.5
    w, k = Canvas(x0, x1, z0, z1, 40), Canvas(x0, x1, z0, z1, 40)
    fuji(w, -24.7, 140.2, 9.4)
    w.text("ATARI", -17.5, 144.9, 9.4, SANS_BOLD, 26.3, .22, anchor="l")
    w.ring(11.2, 148.2, .8, .16)
    w.text("R", 11.2, 148.2, .8, SANS_BOLD)
    w.text("MODEL NO: SC1224", -30.7, 133.6, 2.0, SANS_BOLD, 34.0, .08, anchor="l")
    for s, z, wd in (("POWER:  220V ~  50Hz 0.4 A", 126.4, 38.9), ("SERIAL NO:", 122.4, 15.8), ("ATARI CORP", 117.5, 17.2), ("1196 BORREGAS AVENUE SUNNYVALE", 114.3, 53.2),
                     ("CA 94086", 111.0, 13.2), ("MANUFACTURED:", 106.3, 24.5), ("MADE IN KOREA", 99.1, 23.0)):
        w.text(s, -30.7, z, 1.8, SANS, wd, anchor="l")
    w.rrect(41.9, 102.7, 99.2, 141.2, 2.0, .25)
    for s, z, wd in (("FUNKENSTÖRT NACH", 137.0, 34.4), ("DBP-VERFÜGUNG 1046/84.", 132.1, 41.8), ("DIE IN DEM GERÄT ENTSTEHENDE", 121.6, 55.3), ("RÖNTGENSTRAHLUNG IST", 117.0, 41.9),
                     ("AUSREICHEND ABGESCHIRMT.", 112.3, 48.5), ("ORTSDOSISLEISTUNG", 107.7, 34.6), ("KLEINER ALS 10 µR/h.", 103.1, 34.0)):
        w.text(s, 44.7, z, 2.2, SANS, wd, anchor="l")
    k.text("N1664001985", -8.4, 122.2, 3.3, SERIF, 37.4, anchor="l")
    k.text("JUNE 1986", 1.8, 111.2, 2.5, SANS_BOLD, 15.5, anchor="l")
    return w, k


def panel_decals():
    """Print and holes of the socket panel, in (-x, z)."""
    x0, x1, z0, z1 = L.PANEL
    w, hole = Canvas(x0, x1, z0, z1, 40), Canvas(x0, x1, z0, z1, 40)
    w.text("Power", L.INLET[0] - 3.0, L.POWER_Z, 2.8, SANS, anchor="r")
    w.text("Video", L.GROMMET[1] + 3.2, L.VIDEO_Z, 2.8, SANS, anchor="l")
    for x, s in L.TRIMS:
        w.text(s, x + (2.5 if s == "H.Position" else 0), L.TRIM_TEXT_Z, 2.7, SANS)
        hole.disc(x, L.TRIM_Z, 3.2)
    return w, hole


def side_decal():
    """The names of the wheels on the hood's right side, in (y, z)."""
    c = Canvas(60, L.HOOD_Y, 30, 140, 32)
    for z, s in L.KNOBS:
        c.text(s, L.HOOD_Y - 7.5, z + 1.0, 2.5, SANS, bold=.05, anchor="r")
    return c


# ---------------------------------------------------------------- raster

def raster(t):
    uv = t["uv"].copy()
    uv[..., 1] = 1 - uv[..., 1]
    uv = uv * SIZE
    tid = np.full((SIZE, SIZE), -1, np.int32)
    bar = np.zeros((SIZE, SIZE, 2), np.float32)
    best = np.full((SIZE, SIZE), -9., np.float32)
    P = 1.0  # overdraw a little so edges are covered
    for i, (a, b, c) in enumerate(uv):
        den = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1])
        if abs(den) < 1e-6:
            continue
        lo = np.maximum(np.floor(np.minimum(np.minimum(a, b), c) - P), 0).astype(int)
        hi = np.minimum(np.ceil(np.maximum(np.maximum(a, b), c) + P), SIZE).astype(int)
        X, Y = np.meshgrid(np.arange(lo[0], hi[0]) + .5, np.arange(lo[1], hi[1]) + .5)
        w0 = ((b[1] - c[1]) * (X - c[0]) + (c[0] - b[0]) * (Y - c[1])) / den
        w1 = ((c[1] - a[1]) * (X - c[0]) + (a[0] - c[0]) * (Y - c[1])) / den
        w2 = 1 - w0 - w1
        e = [np.hypot(*(b - c)), np.hypot(*(c - a)), np.hypot(*(a - b))]
        dist = np.minimum(np.minimum(w0 * abs(den) / max(e[0], 1e-6), w1 * abs(den) / max(e[1], 1e-6)), w2 * abs(den) / max(e[2], 1e-6))
        s = np.s_[lo[1]:hi[1], lo[0]:hi[0]]
        m = (dist > -P) & (dist > best[s]) & (best[s] < 0)
        tid[s][m] = i
        best[s][m] = dist[m]
        bar[s][m] = np.stack([w0[m], w1[m]], -1)
    return tid, bar


def noise(p, scale, seed):
    """Trilinear value noise, roughly -1..1."""
    q = p / scale + 1000
    i = np.floor(q).astype(np.int64)
    f = (q - i).astype(np.float32)
    f = f * f * (3 - 2 * f)
    tab = np.random.default_rng(seed).uniform(-1, 1, 65536).astype(np.float32)
    r = 0
    for dx in (0, 1):
        for dy in (0, 1):
            for dz in (0, 1):
                h = tab[(((i[:, 0] + dx) * 73856093) ^ ((i[:, 1] + dy) * 19349663) ^ ((i[:, 2] + dz) * 83492791)) & 65535]
                r = r + h * np.abs(1 - dx - f[:, 0]) * np.abs(1 - dy - f[:, 1]) * np.abs(1 - dz - f[:, 2])
    return r


# ---------------------------------------------------------------- vents

def row(u, count, pitch, width, thin=0.0):
    """A row of slots around 0: how much of one is at u."""
    half = (count - 1) / 2
    k = np.clip(np.round(u / pitch + half), 0, count - 1) - half
    return line(u - k * pitch, width - thin, .16)


def within(x, a, b, soft=.15):
    return step(a - soft, a + soft, x) * (1 - step(b - soft, b + soft, x))


def vents(p, n, thin=0.0):
    """How open each point of the case is, and how deep a slot goes there."""
    x, y, z = p.T
    slot, deep = np.zeros(len(p), np.float32), np.ones(len(p), np.float32)

    def put(where, s, d=1.0):
        k = where & (s > slot)
        slot[k] = s[k]
        deep[k] = np.broadcast_to(d, len(p))[k]

    y0, y1, rows = L.SIDE_VENT
    wall = (np.abs(n[:, 0]) > .7) & (y > L.HOOD_Y + 1)
    count = int(round((y1 - y0 - L.SLOT) / L.PITCH)) + 1
    for z0, z1 in rows:
        put(wall, row(y - (y0 + y1) / 2, count, L.PITCH, L.SLOT, thin) * within(z, z0, z1))
    a, b, rows = L.BACK_VENT
    back = (n[:, 1] > .8) & (y > L.BACK_Y - 1)
    count = int(round((b - a - L.BACK_SLOT) / L.BACK_PITCH)) + 1
    for i, (z0, z1) in enumerate(rows):
        for s in (1, -1):
            blind = (i == 1) & (-x < -76)
            put(back, row(-x - s * (a + b) / 2, count, L.BACK_PITCH, L.BACK_SLOT, thin) * within(z, z0, z1), np.where(blind, .25, 1.0))
    # Under the top edge of the hood's back
    hood = (n[:, 1] > .8) & (np.abs(y - L.HOOD_Y) < 1) & (z > L.top(L.HOOD_Y) + 6)
    for s in (1, -1):
        put(hood, row(x - s * 42, 14, 3.4, 1.5, thin) * within(z, L.HOOD[2] - 14, L.HOOD[2] - 8.5), .6)
    return slot, deep


# ---------------------------------------------------------------- paint

def paint(t, tid, bar):
    N = len(tid)
    w = np.stack([bar[:, 0], bar[:, 1], 1 - bar.sum(1)], 1)
    pos = (t["pos"][tid] * w[..., None]).sum(1).astype(np.float32)
    nrm = t["nrm"][tid].astype(np.float32)
    mat = t["mat"][tid]
    mats = [str(s) for s in t["mats"]]
    col = np.zeros((N, 3), np.float32)
    rough, metal = np.full(N, .5, np.float32), np.zeros(N, np.float32)
    h = np.zeros(N, np.float32)  # height, mm
    aoe = np.full(N, .35, np.float32)  # how much occlusion darkens the colour
    is_ = lambda n: mat == mats.index(n)
    aoe[is_("foot") | is_("badge") | is_("label")] = .05
    aoe[is_("base") | is_("panel")] = .12
    for n, (c, r, m) in PAL.items():
        k = is_(n)
        col[k], rough[k], metal[k] = c, r, m

    # ---- plastics
    k = np.where(is_("case") | is_("frame") | is_("base") | is_("panel"))[0]
    p, n, m = pos[k], nrm[k], mat[k]
    x, y, z = p.T
    c = np.broadcast_to(CASE, (len(k), 3)).astype(np.float32).copy()
    c[m == mats.index("base")] *= .985
    blot = noise(p, 45, 3) + .5 * noise(p, 14, 4)
    fine = .6 * noise(p, .5, 1) + .4 * noise(p, .27, 2)
    c *= (1 + .01 * blot + .014 * fine)[:, None]
    hh = fine * .014
    r = .55 + .03 * blot + .05 * fine

    # The seam between the front piece and the hood
    case = m == mats.index("case")
    sm = line(y - L.SEAM_Y, .5) * case * (np.abs(n[:, 1]) < .5) * (y < L.HOOD_Y - 8)
    hh -= .4 * sm
    c = mix(c, srgb(70, 70, 66), .8 * sm)

    # ---- vents
    slot, deep = vents(p, n)
    slot, core = slot * case, vents(p, n, .7)[0]
    floor = mix(np.broadcast_to(CASE * .6, c.shape), np.where((np.abs(n[:, :1]) > .7), srgb(92, 94, 94), DARK), np.clip((deep * (.55 + .45 * core) - .3) / .5, 0, 1))
    c = c * (1 - slot[:, None]) + floor * slot[:, None]
    hh -= slot * np.clip(.25 + .75 * deep, 0, 1) * .75
    r = r * (1 - slot) + .8 * slot

    # ---- the hood's back: two screws in wells
    hood = case & (n[:, 1] > .8) & (np.abs(y - L.HOOD_Y) < 1)
    for s in (1, -1):
        d = np.hypot(x - s * 118, z - (L.HOOD[2] - 11.5))
        v = hood * (1 - step(3.6, 3.9, d))
        c = mix(c, srgb(60, 60, 58), v)
        c = mix(c, srgb(170, 150, 96), hood * (1 - step(2.4, 2.6, d)))
        hh -= .8 * v

    # ---- the names of the wheels
    q = np.where(case & (n[:, 0] > .8) & (y < L.HOOD_Y))[0]
    v = side_decal().at(y[q], z[q])
    c[q] = mix(c[q], WHITE, v * .85)

    # ---- the socket panel
    pn = m == mats.index("panel")
    q = np.where(pn)[0]
    wh, hole = panel_decals()
    X, Z = -x[q], z[q]
    x0, x1, z0, z1 = L.PANEL
    edge = np.minimum(np.minimum(X - x0, x1 - X), np.minimum(Z - z0, z1 - Z))
    c[q] *= 1.03
    c[q] = mix(c[q], CASE * .62, .45 * (1 - step(.25, .6, edge)))
    hh[q] -= .3 * (1 - step(.2, .7, edge))
    c[q] = mix(c[q], srgb(236, 236, 230), wh.at(X, Z) * .9)
    v = hole.at(X, Z)
    c[q] = mix(c[q], DARK, v)
    hh[q] -= .9 * hole.at(X, Z, .12)
    r[q] = r[q] * (1 - v) + .9 * v
    col[k], rough[k], h[k] = c, r, hh

    # ---- the badge
    k = np.where(is_("badge"))[0]
    x, z = pos[k, 0], pos[k, 2]
    x0, x1, z0, z1, sl = L.BADGE
    u = x - sl * (z - z0) / (z1 - z0)
    edge = np.minimum(np.minimum(u - x0, x1 - sl - u) * .7, np.minimum(z - z0, z1 - z))
    brush = noise(pos[k] * (.04, 1, 4), .16, 21)
    c = BADGE * (1 + .035 * brush)[:, None]
    c = mix(c, srgb(84, 84, 78), 1 - step(.12, .3, edge))
    white, blue = badge_decals()
    c = mix(c, WHITE, white.at(x, z))
    c = mix(c, BLUE, blue.at(x, z))
    col[k], rough[k], h[k] = c, .36, .05 * white.at(x, z) + .05 * blue.at(x, z)

    # ---- the rating plate
    k = np.where(is_("label"))[0]
    X, z = -pos[k, 0], pos[k, 2]
    x0, x1, z0, z1 = L.PLATE
    dx, dz = np.abs(X - (x0 + x1) / 2) - ((x1 - x0) / 2 - 3), np.abs(z - (z0 + z1) / 2) - ((z1 - z0) / 2 - 3)
    sd = np.hypot(np.maximum(dx, 0), np.maximum(dz, 0)) + np.minimum(np.maximum(dx, dz), 0) - 3
    wh, ink = plate_decals()
    zd = z - z1 + 154.5
    c = PLATE * (1 + .012 * noise(pos[k], 30, 8))[:, None]
    c = mix(c, WHITE * .97, wh.at(X, zd) * .93)
    worn = 1 - .3 * step(.3, .9, noise(pos[k], .5, 11))
    c = mix(c, srgb(30, 30, 34), ink.at(X, zd) * worn)
    out = step(-.25, .05, sd)
    c = mix(c, CASE * .7, out * (1 - step(.3, .5, sd)))
    c = mix(c, CASE, step(.3, .5, sd))
    col[k], rough[k], h[k] = c, .42 + .13 * step(.3, .5, sd), -.25 * out * (1 - step(.3, .5, sd)) - .12 * (1 - out)

    # ---- inlet and grommet
    k = np.where(is_("black") & (nrm[:, 1] > .8))[0]
    X, z = -pos[k, 0], pos[k, 2]
    x0, x1, z0, z1 = L.INLET
    q = X < x1 + 1
    dx, dz = np.abs(X - (x0 + x1) / 2) - 9.5, np.abs(z - (z0 + z1) / 2) - 5.6
    sd = np.hypot(np.maximum(dx, 0), np.maximum(dz, 0)) + np.minimum(np.maximum(dx, dz), 0) - 2.5
    v = q * (1 - step(-.15, .15, sd))
    c = mix(col[k], srgb(6, 6, 6), v)
    pins = np.maximum(np.maximum(line(X - (x0 + x1) / 2 - 7, 2.0), line(X - (x0 + x1) / 2 + 7, 2.0)) * line(z - (z0 + z1) / 2 + 1.3, 5.2), line(X - (x0 + x1) / 2, 2.0) * line(z - (z0 + z1) / 2 - 1.5, 5.2))
    c = mix(c, srgb(150, 148, 140), pins * q)
    hh = -1.2 * v + .8 * pins * q
    x0, x1, z0, z1 = L.GROMMET
    q = X > x0 - 1
    d = np.hypot(X - (x0 + x1) / 2, z - (z0 + z1) / 2 + 1.5)
    v = q * (1 - step(4.3, 4.6, d))
    c = mix(c, srgb(4, 4, 4), v)
    ln = q * line(z - z1 + 5.5, .5)
    c = mix(c, srgb(6, 6, 6), ln)
    col[k], h[k] = c, hh - 1.0 * v - .3 * ln

    # ---- the wheels
    k = np.where(is_("knob"))[0]
    p, n = pos[k], nrm[k]
    y0, rr, _, x1 = L.KNOB
    zs = np.array([z for z, _ in L.KNOBS])
    z0 = zs[np.argmin(np.abs(p[:, 2:3] - zs[None]), 1)]
    d, a = np.hypot(p[:, 1] - y0, p[:, 2] - z0), np.arctan2(p[:, 2] - z0, p[:, 1] - y0)
    side = n[:, 0] < .5
    side = n[:, 0] < .9
    band = side.astype(np.float32)
    rib = np.cos(a * 56) * (n[:, 0] < .5)
    c = mix(col[k], srgb(24, 24, 25) * 1.0, band)
    c *= (1 + .25 * rib * band)[:, None]
    col[k], h[k], rough[k] = c, .2 * rib * band, .5

    # ---- the cross of the screw
    k = np.where(is_("metal") & (nrm[:, 1] > .8))[0]
    dx, dz = -pos[k, 0] - L.SCREW[0], pos[k, 2] - L.SCREW[1]
    v = np.maximum(line(dx, .9) * (np.abs(dz) < 2.6), line(dz, .9) * (np.abs(dx) < 2.6))
    col[k] *= (1 - .75 * v)[:, None]
    h[k] = -.4 * v
    return col, rough, metal, h, aoe


def dilate(img, mask, n):
    img, mask = img.copy(), mask.copy()
    for _ in range(n):
        for ax, s in ((0, 1), (0, -1), (1, 1), (1, -1)):
            m = np.roll(mask, s, ax) & ~mask
            img[m] = np.roll(img, s, ax)[m]
            mask |= m
    return img


def half(a):
    return (a[::2, ::2] + a[1::2, ::2] + a[::2, 1::2] + a[1::2, 1::2]) / 4


def fill(img, mask):
    """Spread the islands over the background, so far mips do not go black."""
    w = mask.astype(np.float32)[..., None]
    lv = [(img * w, w)]
    while lv[-1][0].shape[0] > 1:
        lv.append(tuple(half(a) for a in lv[-1]))
    out = lv[-1][0] / np.maximum(lv[-1][1], 1e-6)
    for c, a in reversed(lv[:-1]):
        up = out.repeat(2, 0).repeat(2, 1)
        out = np.where(a > 1e-4, c / np.maximum(a, 1e-6), up)
    return out


def main():
    t = dict(np.load(os.path.join(WORK, "tris.npz")))
    tid, bar = raster(t)
    mask = tid >= 0
    e1, e2 = t["pos"][:, 1] - t["pos"][:, 0], t["pos"][:, 2] - t["pos"][:, 0]
    u1, u2 = t["uv"][:, 1] - t["uv"][:, 0], t["uv"][:, 2] - t["uv"][:, 0]
    a3 = np.linalg.norm(np.cross(e1, e2), axis=1)
    a2 = np.abs(u1[:, 0] * u2[:, 1] - u1[:, 1] * u2[:, 0]) * SIZE ** 2
    mpt = np.sqrt(a3 / np.maximum(a2, 1e-9))  # mm per texel
    mats = [str(s) for s in t["mats"]]
    print("atlas fill %.0f%%" % (100 * mask.mean()), "texels per mm", {m: round(float(1 / np.median(mpt[t["mat"] == i])), 1) for i, m in enumerate(mats) if (t["mat"] == i).any()})
    col, rough, metal, h, aoe = paint(t, tid[mask], bar[mask])

    def full(v, n=10):
        a = np.zeros((SIZE, SIZE) + v.shape[1:], np.float32)
        a[mask] = v
        return dilate(a, mask, n)

    H, S = full(h), full(np.clip(mpt[tid[mask]], .02, 1).astype(np.float32))
    S[S == 0] = 1
    gx = (np.roll(H, -1, 1) - np.roll(H, 1, 1)) / (2 * S)
    gy = (np.roll(H, -1, 0) - np.roll(H, 1, 0)) / (2 * S)
    nm = np.stack([-gx, gy, np.ones_like(H)], -1)
    nm = half(nm / np.linalg.norm(nm, axis=-1, keepdims=True))
    nm /= np.linalg.norm(nm, axis=-1, keepdims=True)

    ao = np.load(os.path.join(WORK, "ao.npy"))[::-1]
    ao4 = np.asarray(Image.fromarray(ao).resize((SIZE, SIZE), Image.BILINEAR))
    C = full(col) * (np.clip(ao4, 0, 1) ** full(aoe))[..., None]
    orm = np.stack([ao, half(full(rough)), half(full(metal))], -1)
    C = fill(C, dilate(mask.astype(np.float32), mask, 10) > 0)
    for a, n in ((C, "basecolor"), (orm, "orm"), (nm * .5 + .5, "normal")):
        Image.fromarray((np.clip(a, 0, 1) * 255 + .5).astype(np.uint8)).save(os.path.join(HERE, "textures", f"sc1224_{n}.png"))


main()
