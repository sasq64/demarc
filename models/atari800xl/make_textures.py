"""Paint the 800XL's atlas from the triangles and occlusion build_atari800xl.py dumped.
  python3 make_textures.py <workdir>"""

import math
import os
import sys

sys.dont_write_bytecode = True
import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

import layout as L

HERE = os.path.dirname(os.path.abspath(__file__))
WORK = sys.argv[1]
FONTS = os.path.join(HERE, "../a1200/fonts")
BOLD, REG, CN = "texgyreheros-bold.otf", "texgyreheros-regular.otf", "texgyreheroscn-bold.otf"
SIZE = 4096
srgb = lambda *c: np.array(c, np.float32) / 255

BEIGE, BROWN, KEY = (205, 191, 175), (47, 40, 34), (39, 33, 29)
WHITE, CREAM, INK = (232, 228, 216), (196, 190, 164), (24, 22, 21)
ALU, DOOR, BADGE = (200, 200, 198), (168, 170, 172), (196, 197, 198)
PAL = dict(
    well=(srgb(15, 13, 12), .8, 0), black=(srgb(17, 17, 18), .5, 0), rubber=(srgb(24, 24, 25), .85, 0),
    red=(srgb(150, 150, 150), .4, 0), led=(srgb(120, 18, 12), .12, 0), metal=(srgb(*ALU), .34, 1),
    door=(srgb(*DOOR), .36, 1), badge=(srgb(*BADGE), .3, 1))


# ---------------------------------------------------------------- decals

_fonts = {}


def font(cap, name, d):
    """Size giving capitals cap mm high."""
    k = (round(cap * d, 2), name)
    if k not in _fonts:
        f = ImageFont.truetype(os.path.join(FONTS, name), 1000)
        b = f.getbbox("H")
        _fonts[k] = ImageFont.truetype(os.path.join(FONTS, name), 1000 * cap * d / (b[3] - b[1]))
    return _fonts[k]


class Canvas:
    """Colour picture and ink mask addressed in mm, y up."""

    def __init__(s, x0, x1, y0, y1, d=20, bg=(0, 0, 0)):
        s.b, s.D = (x0, x1, y0, y1), d
        size = (int((x1 - x0) * d), int((y1 - y0) * d))
        s.im, s.mk = Image.new("RGB", size, bg), Image.new("L", size, 0)
        s.d, s.dm = ImageDraw.Draw(s.im), ImageDraw.Draw(s.mk)

    def p(s, x, y):
        return ((x - s.b[0]) * s.D, (s.b[3] - y) * s.D)

    def text(s, t, x, y, cap, col=WHITE, align="l", name=BOLD, track=0.0, maxw=None, bold=0.0, m=255):
        """Text with its baseline at y. Returns its width in mm."""
        f = font(cap, name, s.D)
        adv = [f.getlength(c) * ((.3 if t[i + 1:i + 2] in ("$", "#") else .8) if c == " " else 1) + track * s.D for i, c in enumerate(t)]
        w = sum(adv) - track * s.D
        h = int(cap * s.D * 2)
        tmp = Image.new("L", (int(w + 2 * h), 3 * h), 0)
        d = ImageDraw.Draw(tmp)
        cx = h
        for c, a in zip(t, adv):
            d.text((cx, 2 * h), c, font=f, fill=255, anchor="ls", stroke_width=bold * s.D)
            cx += a
        if maxw and w > maxw * s.D:
            k = maxw * s.D / w
            tmp = tmp.resize((int(tmp.width * k), tmp.height), Image.LANCZOS)
            w, h0 = w * k, h * k
        else:
            h0 = h
        px, py = s.p(x, y)
        px -= {"l": 0, "c": w / 2, "r": w}[align] + h0
        at = (int(round(px)), int(round(py - 2 * h)))
        s.im.paste(col, at, tmp)
        s.mk.paste(m, at, tmp)
        return w / s.D

    def poly(s, pts, col=WHITE, m=255):
        q = [s.p(*a) for a in pts]
        s.d.polygon(q, fill=col)
        s.dm.polygon(q, fill=m)

    def rect(s, x0, x1, y0, y1, col=WHITE, m=255):
        s.poly([(x0, y0), (x1, y0), (x1, y1), (x0, y1)], col, m)

    def line(s, pts, w, col=WHITE, m=255, closed=False):
        q = [s.p(*a) for a in pts]
        if closed:
            q += q[:2]
        wd = max(1, round(w * s.D))
        s.d.line(q, fill=col, width=wd, joint="curve")
        s.dm.line(q, fill=m, width=wd, joint="curve")

    def disc(s, x, y, r, col=WHITE, m=255):
        a, b = s.p(x, y)
        e = (a - r * s.D, b - r * s.D, a + r * s.D, b + r * s.D)
        s.d.ellipse(e, fill=col)
        s.dm.ellipse(e, fill=m)

    def rgb(s):
        return np.asarray(s.im, np.float32) / 255

    def mask(s, blur=0.0):
        im = s.mk.filter(ImageFilter.GaussianBlur(blur * s.D)) if blur else s.mk
        return np.asarray(im, np.float32) / 255


def sample(a, cv, x, y):
    x0, x1, y0, y1 = cv.b
    u = np.clip((x - x0) * cv.D - .5, 0, a.shape[1] - 1.01)
    v = np.clip((y1 - y) * cv.D - .5, 0, a.shape[0] - 1.01)
    iu, iv = u.astype(int), v.astype(int)
    fu, fv = u - iu, v - iv
    if a.ndim == 3:
        fu, fv = fu[:, None], fv[:, None]
    r = (a[iv, iu] * (1 - fu) + a[iv, iu + 1] * fu) * (1 - fv) + (a[iv + 1, iu] * (1 - fu) + a[iv + 1, iu + 1] * fu) * fv
    inside = (x >= x0) & (x <= x1) & (y >= y0) & (y <= y1)
    return r * (inside[:, None] if a.ndim == 3 else inside)



def boxed(c, x0, x1, y0, y1, r=.7, col=WHITE):
    c.rect(x0 + r, x1 - r, y0, y1, col)
    c.rect(x0, x1, y0 + r, y1 - r, col)
    for qx in (x0 + r, x1 - r):
        for qy in (y0 + r, y1 - r):
            c.disc(qx, qy, r, col)


def arrow_glyph(c, x, y, d, col):
    """A thin arrow with a head, pointing d = < > ^ v."""
    f = {"^": lambda u, v: (v, u), "v": lambda u, v: (v, -u), ">": lambda u, v: (u, v), "<": lambda u, v: (-u, v)}[d]
    P = lambda u, v: (x + f(u, v)[0], y + f(u, v)[1])
    c.line([P(-1.5, 0), P(1.3, 0)], .34, col)
    c.poly([P(1.6, 0), P(.3, .85), P(.3, -.85)], col)


def fuji(c, x, y, h, col):
    """The three-stroke mark, from shapes."""
    w = h * .13
    c.rect(x - w, x + w, y, y + h, col)
    for s in (-1, 1):
        pts = []
        for i in range(13):
            t = i / 12
            pts.append((x + s * (w * 2.6 + h * .42 * t ** 2.2), y + h * (1 - t)))
        c.line(pts, w * 2, col)


def key_decal(name, w):
    hd = L.KEY_D / 2
    c = Canvas(-w / 2, w / 2, -hd, hd, 24, KEY)
    cv = 1.05
    kind = L.LEGENDS[name]
    if kind[0] == "letter":
        c.text(kind[1], 0, cv - 3.1, 6.2, WHITE, "c", REG, bold=.02)
    elif kind[0] == "two":
        s, m = kind[1], kind[2]
        if s == '"':
            for dx in (-.65, .65):
                c.line([(dx, cv + 3.2), (dx, cv + 5.4)], .45, WHITE)
        elif s == "'":
            c.line([(-.35, cv + 3.0), (.45, cv + 5.3)], .45, WHITE)
        elif s in "[]":
            sg = 1 if s == "[" else -1
            c.line([(sg * 1.3, cv + 5.6), (-sg * 1.3, cv + 5.6), (-sg * 1.3, cv + 1.6), (sg * 1.3, cv + 1.6)], .5, WHITE)
        elif s == ":":
            for dy in (2.0, 4.4):
                c.disc(0, cv + dy, .5, WHITE)
        else:
            c.text(s, 0, cv + 1.3, 4.1, WHITE, "c", REG, bold=.04)
        if m == "1":
            c.line([(0, cv - 5.4), (0, cv - .9)], .5, WHITE)
        elif m == ".":
            c.disc(0, cv - 4.4, .6, WHITE)
        elif m in ",;":
            if m == ";":
                c.disc(0, cv - 1.9, .5, WHITE)
            c.disc(0, cv - 4.3, .55, WHITE)
            c.line([(.3, cv - 4.5), (-.35, cv - 5.7)], .4, WHITE)
        elif m == "/":
            c.line([(-1.1, cv - 5.4), (1.1, cv - .9)], .5, WHITE)
        else:
            c.text(m, 0, cv - 5.4, 4.5, WHITE, "c", REG, bold=.04)
    elif kind[0] == "word":
        c.text(kind[1], 0, cv + 3.0, 2.3, WHITE, "c", CN, track=.12)
        sg = 1 if kind[2] == "<" else -1
        c.line([(sg * 1.9, cv - 1.2), (-sg * 1.9, cv - 3.0), (sg * 1.9, cv - 4.8)], .48, WHITE)
    elif kind[0] == "small":
        n = len(kind[1])
        for i, t in enumerate(kind[1]):
            c.text(t, 0, cv - 1.15 + (n - 1) * 1.7 - i * 3.4, 2.35, WHITE, "c", CN, track=.14)
    elif kind[0] == "tab":
        boxed(c, -9.2, -2.2, cv + 1.0, cv + 5.2)
        c.text("CLR", -5.7, cv + 1.95, 2.35, KEY, "c", CN, track=.14)
        c.text("SET", 4.6, cv + 1.95, 2.35, WHITE, "c", CN, track=.14)
        c.text("TAB", -.6, cv - 3.6, 2.35, WHITE, "c", CN, track=.14)
    elif kind[0] == "boxed":
        boxed(c, -8.9, 8.9, cv - 2.2, cv + 2.2)
        c.text(kind[1], 0, cv - 1.15, 2.35, KEY, "c", CN, track=.16)
    elif kind[0] == "inverse":
        a, b, lo, hi = -3.1, 3.1, cv - 2.0, cv + 2.0
        c.line([(a, lo), (b, lo), (b, hi), (a, hi)], .4, WHITE, closed=True)
        c.poly([(a, lo), (b, lo), (b, hi)], WHITE)
    elif kind[0] == "arrow":
        _, d, s, m = kind
        boxed(c, -5.0, -.4, cv + .9, cv + 5.5, .8)
        arrow_glyph(c, -2.7, cv + 3.2, d, KEY)
        if s == "_":
            c.line([(1.2, cv + 3.9), (5.0, cv + 3.9)], .42, WHITE)
        elif s == "|":
            c.line([(3.2, cv + 1.3), (3.2, cv + 5.3)], .42, WHITE)
        elif s == "\\":
            c.line([(1.9, cv + 5.3), (4.6, cv + 1.3)], .42, WHITE)
        elif s == "^":
            c.line([(1.4, cv + 1.3), (3.3, cv + 5.3), (5.2, cv + 1.3)], .42, WHITE)
        if m == "-":
            c.line([(-2.0, cv - 3.2), (2.0, cv - 3.2)], .5, WHITE)
        elif m == "=":
            for dy in (-.9, .9):
                c.line([(-2.1, cv - 3.2 + dy), (2.1, cv - 3.2 + dy)], .5, WHITE)
        elif m == "+":
            c.line([(-2.1, cv - 3.2), (2.1, cv - 3.2)], .5, WHITE)
            c.line([(0, cv - 5.3), (0, cv - 1.1)], .5, WHITE)
        else:
            for i in range(3):
                t = math.radians(90 + 60 * i)
                c.line([(-1.5 * math.cos(t), cv - 3.2 - 1.5 * math.sin(t)), (1.5 * math.cos(t), cv - 3.2 + 1.5 * math.sin(t))], .42, WHITE)
    return c


def strip_decal():
    """The glossy strip beside the console keys, in the bezel's (x, u)."""
    a, b = L.STRIP
    c = Canvas(a - 1, b + 1, 0, 146, 20, (0, 0, 0))
    for t, u in L.LABELS:
        c.text(t, L.STRIP_X, u - 1.25, 2.5, CREAM, "c", CN, track=.1, maxw=b - a - 2.5)
    return c


def badge_decal():
    a, b, lo, hi, _ = L.BADGE
    c = Canvas(a, b, lo, hi, 24, BADGE)
    c.line([(a + .35, lo + .35), (b - .35, lo + .35), (b - .35, hi - .35), (a + .35, hi - .35)], .3, (60, 60, 62), closed=True)
    y = lo + 2.0
    x = a + 4.0
    x += c.text("ATARI", x, y, 4.7, INK, name=BOLD, track=.1) + 2.2
    x += c.text("800", x, y, 4.7, INK, name=REG, track=.05) + 1.2
    c.text("XL", x, y, 4.7, INK, name=REG, track=.05)
    return c


def rear_decal():
    """Rear panel in (-x, z), as read from behind: the moulded names."""
    c = Canvas(-L.HW, L.HW, 0, 42, 16)
    T = lambda t, x, z, cap=2.3: c.text(t, -x, z, cap, WHITE, "c", REG, track=.35, bold=.03)
    T("PERIPHERAL", sum(L.SIO[:2]) / 2, 6.6)
    x = sum(L.PBI[:2]) / 2
    T("PARALLEL  BUS", x, 23.2)
    for s in (-1, 1):
        e = -x + s * 43
        c.line([(-x + s * 15, 24.3), (e, 24.3), (e, 22.0)], .25)
    T("MONITOR", L.MONITOR[0], 8.6)
    T("TV", L.TV[0], 8.6)
    T("POWER  IN", L.POWER[0], 8.4)
    T("(DC)", L.POWER[0], 5.2, 2.0)
    x = sum(L.SWITCH[:2]) / 2
    T("POWER", x, 36.2)
    T("ON", x, 32.4)
    T("OFF", x, 7.4)
    return c


def end_decal():
    """Right end in (y, z)."""
    c = Canvas(0, L.DEPTH, 0, 60, 16)
    m = (L.JOY[0][1] + L.JOY[1][0]) / 2
    c.text("CONTROLLERS", m, 9.5, 1.7, WHITE, "c", REG, track=.3, bold=.03)
    c.text("1", sum(L.JOY[0]) / 2, 9.5, 1.7, WHITE, "c", REG, bold=.03)
    c.text("2", sum(L.JOY[1]) / 2, 9.5, 1.7, WHITE, "c", REG, bold=.03)
    for s in (-1, 1):
        c.line([(m + s * 10.5, 10.3), (m + s * 14.5, 10.3)], .25)
    return c


def under_decal():
    """Underside in (-x, y), so it reads right from below. Guessed."""
    c = Canvas(-L.HW, L.HW, 0, L.DEPTH, 10, BEIGE)
    x0, x1, y, p, n = L.UNDER_VENTS
    for i in range(n):
        c.rect(x0, x1, y + i * p * 2, y + i * p * 2 + p, (10, 9, 8))
    for x, y in L.SCREWS:
        c.disc(-x, y, 3.2, (60, 55, 50), 200)
        c.disc(-x, y, 2.0, (120, 118, 112), 200)
    a, b, lo, hi = L.UNDER_LABEL
    c.rect(a, b, lo, hi, (188, 188, 186), 100)
    fuji(c, a + 12, hi - 20, 13, INK)
    c.text("ATARI", a + 23, hi - 13, 6.5, INK, name=BOLD, m=100)
    c.text("800XL HOME COMPUTER", a + 23, hi - 19.5, 2.6, INK, name=REG, m=100)
    c.text("MODEL 800XL", a + 6, lo + 22, 2.4, INK, name=REG, m=100)
    c.text("5V DC  1.5A  7.5W", a + 6, lo + 17, 2.4, INK, name=REG, m=100)
    c.text("SERIAL NO.  AT 83 0412558", a + 6, lo + 11, 2.4, INK, name=REG, m=100)
    c.text("ATARI, INC.  MADE IN TAIWAN", a + 6, lo + 5, 2.2, INK, name=REG, m=100)
    return c


def pins(p0, p1, rows, r=.55):
    """Mask of contact pins: rows of (count, b), spread between p0 and p1 along a."""
    def f(a, b):
        m = np.zeros(len(a), bool)
        for n, bb, ins in rows:
            for i in range(n):
                aa = p0 + ins + (p1 - p0 - 2 * ins) * i / (n - 1)
                m |= np.hypot(a - aa, b - bb) < r
        return m
    return f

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
        # signed distance to the nearest edge, in pixels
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

    def h(a, b, c):
        return tab[((a * 73856093) ^ (b * 19349663) ^ (c * 83492791)) & 65535]

    r = 0
    for dx in (0, 1):
        for dy in (0, 1):
            for dz in (0, 1):
                r = r + h(i[:, 0] + dx, i[:, 1] + dy, i[:, 2] + dz) * np.abs(1 - dx - f[:, 0]) * np.abs(1 - dy - f[:, 1]) * np.abs(1 - dz - f[:, 2])
    return r


def step(e0, e1, x):
    t = np.clip((x - e0) / (e1 - e0), 0, 1)
    return t * t * (3 - 2 * t)



def paint(t, tid, bar):
    N = len(tid)
    tri = t["pos"][tid]
    w = np.stack([bar[:, 0], bar[:, 1], 1 - bar.sum(1)], 1)
    pos = (tri * w[..., None]).sum(1).astype(np.float32)
    nrm = t["nrm"][tid].astype(np.float32)
    mat, obj = t["mat"][tid], t["obj"][tid]
    names, mats = [str(s) for s in t["names"]], [str(s) for s in t["mats"]]
    col = np.zeros((N, 3), np.float32)
    rough = np.full(N, .5, np.float32)
    metal = np.zeros(N, np.float32)
    h = np.zeros(N, np.float32)  # height, mm
    aoe = np.full(N, .35, np.float32)  # how much occlusion darkens the colour
    body = obj == names.index("Atari800XL_Body")
    is_ = lambda n: (mat == mats.index(n)) & body
    for n, (c, r, m) in PAL.items():
        k = mat == mats.index(n)
        col[k], rough[k], metal[k] = c, r, m
    mix = lambda a, b, v: a * (1 - v[:, None]) + b * v[:, None]
    full = lambda c, n: np.broadcast_to(srgb(*c), (n, 3)).copy()
    cs, sn = math.cos(L.TILT), math.sin(L.TILT)
    py = L.DEPTH - L.REAR_IN

    def plastic(p, base, amp, fine=.5):
        grain = .6 * noise(p, fine, 1) + .4 * noise(p, fine * .45, 2)
        blot = noise(p, 30, 3) + .5 * noise(p, 11, 4)
        return srgb(*base) * (1 + .02 * blot + 1.2 * grain * amp)[:, None], .52 + .04 * blot + .05 * grain, grain * amp

    # ---- beige case
    for mname in ("case", "cover"):
        k = np.where(is_(mname))[0]
        p, n = pos[k], nrm[k]
        x, y, z = p[:, 0], p[:, 1], p[:, 2]
        c, r, hh = plastic(p, BEIGE, .022)
        # the joint of the two shells on the ends
        sy, sz = zip(*L.SEAM)
        d = np.abs(z - np.interp(y, sy, sz))
        g = (1 - step(.15, .45, d)) * (np.abs(n[:, 0]) > .5) * ~((x > 0) & (y > L.JOY_PANEL[0]) & (y < L.JOY_PANEL[1]) & (z < L.JOY_PANEL[3]))
        c *= (1 - .65 * g)[:, None]
        hh -= .3 * g
        # moulded names
        rd, ed = rear_decal(), end_decal()
        m = sample(rd.mask(.02), rd, -x, z) * (n[:, 1] > .7) * (y < py + 2.5)
        m += sample(ed.mask(.02), ed, y, z) * (n[:, 0] > .7)
        hh += .14 * m
        c *= (1 + .07 * m)[:, None]
        # the cover's catches
        if mname == "cover":
            a, b = L.PBI[:2]
            g = (n[:, 1] > .7) * (np.minimum(np.abs(x - a - 3.5), np.abs(x - b + 3.5)) < .6) * (z > 8) * (z < 13)
            c *= (1 - .7 * g)[:, None]
        # underside
        un = np.where((n[:, 2] < -.7) & (z < L.BOTTOM_Z + .5))[0]
        ud = under_decal()
        um = sample(ud.mask(), ud, -x[un], y[un])
        c[un] = sample(ud.rgb(), ud, -x[un], y[un]) * (c[un] / srgb(*BEIGE))
        hole = np.all(c[un] < .08, axis=1)
        hh[un] -= .6 * hole + .35 * (um > .7)
        r[un] = np.where((um > .3) & (um < .5), .4, r[un])
        # the brown shell's edge on the ends
        eb = (np.abs(n[:, 0]) > .5) & (np.abs(x) > L.HW - L.CHAMFER - .05) & (y < L.BREAK_Y) & (z > L.Z0 + math.tan(L.TILT) * y - L.SIDE_BAND)
        if mname == "case" and eb.any():
            cb, rb, hb = plastic(p[eb], BROWN, .014, .3)
            c[eb], r[eb], hh[eb] = cb, rb - .06, hb
        col[k], rough[k], h[k] = c, r, hh

    # ---- brown bezel, with the glossy strip
    k = np.where(is_("brown"))[0]
    p, n = pos[k], nrm[k]
    x = p[:, 0]
    u, wv = p[:, 1] * cs + (p[:, 2] - L.Z0) * sn, (p[:, 2] - L.Z0) * cs - p[:, 1] * sn
    c, r, hh = plastic(p, BROWN, .014, .3)
    r -= .06
    up = (n[:, 2] > .9) & (wv > -.3)
    a, b = L.STRIP
    s = step(a - .15, a + .15, x) * step(b + .15, b - .15, x) * up
    s *= (u > L.STRIP_U[0] - .05) & (u < L.STRIP_U[1] + .05)
    sd = strip_decal()
    ink = sample(sd.mask(), sd, x, u) * s
    c = mix(mix(c, full((24, 20, 16), len(k)), s), full(CREAM, len(k)), ink)
    r = r * (1 - s) + .14 * s + .2 * ink
    hh = hh * (1 - s) + .25 * (np.minimum(np.abs(x - a), np.abs(x - b)) < .35) * up
    ring = np.hypot(x - L.LED[0], u - L.LED[1])
    c[(ring < L.LED_LENS) & up] = srgb(34, 9, 8)
    col[k], rough[k], h[k] = c, r, hh
    aoe[k] = .3

    # ---- slots: the case's colour at the mouth, dark inside
    k = np.where(is_("slot"))[0]
    p = pos[k]
    dpt = np.minimum(L.DEPTH - p[:, 1], L.HW - np.abs(p[:, 0]))
    c, r, _ = plastic(p, BEIGE, .01)
    v = step(1.2, 4.6, dpt) * step(L.TOP_Z - 2.5, L.TOP_Z - 5.0, p[:, 2])
    col[k], rough[k] = mix(c * .93, full((22, 19, 17), len(k)), v), r
    aoe[k] = .8

    # ---- brushed metal: console keys and blocks, door, badge
    def brushed(p, base, along):
        q = p.copy()
        q[:, along] *= .02
        g = .5 * noise(q, .12, 31) + .3 * noise(q, .3, 32) + .2 * noise(p, 14, 33)
        return srgb(*base) * (1 + .09 * g)[:, None], .34 + .07 * g, .004 * g

    k = np.where(mat == mats.index("metal"))[0]
    p = pos[k].copy()
    fixed = body[k]  # the fixed blocks are in the table's frame, the keys in the bezel's
    p[fixed, 1], p[fixed, 2] = (pos[k][:, 1] * cs + (pos[k][:, 2] - L.Z0) * sn)[fixed], ((pos[k][:, 2] - L.Z0) * cs - pos[k][:, 1] * sn)[fixed]
    col[k], rough[k], h[k] = brushed(p, ALU, 1)
    aoe[k] = .5
    k = np.where(is_("door"))[0]
    p = pos[k]
    c, r, hh = brushed(p, DOOR, 0)
    g = 1 - step(.2, .5, np.abs(p[:, 1] - L.DOOR_SPLIT))
    lowf = step(L.DOOR_SPLIT, L.DOOR_SPLIT - 9, p[:, 1])
    c *= (1 - .85 * g)[:, None] * (1 - .1 * (p[:, 1] < L.DOOR_SPLIT))[:, None]
    col[k], rough[k], h[k] = c, r, hh - .5 * g
    k = np.where(is_("badge"))[0]
    p, n = pos[k], nrm[k]
    c, r, hh = brushed(p, BADGE, 0)
    bd = badge_decal()
    upb = n[:, 2] > .7
    ink = sample(bd.mask(), bd, p[:, 0], p[:, 1]) * upb
    c = mix(c, sample(bd.rgb(), bd, p[:, 0], p[:, 1]), ink)
    col[k], rough[k], h[k] = c, r + .15 * ink, hh

    # ---- sockets
    k = np.where(is_("black"))[0]
    p, n = pos[k], nrm[k]
    x, y, z = p[:, 0], p[:, 1], p[:, 2]
    c, r, hh = full((17, 17, 18), len(k)), np.full(len(k), .5, np.float32), np.zeros(len(k), np.float32)
    silver, m_ = srgb(170, 168, 160), np.zeros(len(k), bool)
    rearf = (n[:, 1] > .7)
    for sx, sz, sr in (L.MONITOR, L.POWER):
        rr, ang = np.hypot(x - sx, z - sz), np.arctan2(z - sz, x - sx)
        f = rearf & (rr < sr + .5)
        c[f & (np.abs(rr - sr * .82) < .3)] = srgb(5, 5, 5)
        c[f & (rr > sr * .82)] = srgb(26, 26, 27)
        npin = 5 if sx == L.MONITOR[0] else 7
        for i in range(npin):
            a = math.radians(-90 + (i - (npin - 1) / 2) * (45 if npin == 5 else 38))
            hole = f & (np.hypot(x - sx - sr * .52 * math.cos(a), z - sz - sr * .52 * math.sin(a)) < .85)
            c[hole] = srgb(3, 3, 3)
            hh[hole] -= .5
        notch = f & (np.abs(x - sx) < 1.3) & (z - sz > sr * .6) & (rr < sr * .82)
        c[notch] = srgb(30, 30, 31)
    a, b, lo, hi = L.SIO
    f = rearf & (x > a) & (x < b) & (y < py - 4)
    mid = (lo + hi) / 2
    # the plug's outline, narrower below, and its two rows of pins
    ins = 2.0 + 2.2 * step(mid + 1, lo + 2, z)
    shell = f & ((np.minimum(x - a, b - x) < ins) | (np.abs(z - mid) > 5.2))
    c[shell] = srgb(36, 36, 37)
    pm = pins(a, b, ((7, mid + 1.7, 5.0), (6, mid - 1.7, 7.0)))(x, z) & f
    c[pm] = silver
    for (a, b) in L.JOY:
        f = (n[:, 0] > .7) & (y > a) & (y < b)
        mid = sum(L.JOY_Z) / 2
        pm = pins(a, b, ((5, mid + 1.4, 4.0), (4, mid - 1.4, 5.4)))(y, z) & f
        c[pm] = silver
        edge = f & ((np.abs(z - mid) > 3.6) | (np.minimum(y - a, b - y) < 2.2))
        c[edge & ~pm] = srgb(34, 34, 35)
    a, b, lo, hi = L.SWITCH
    rock = (x > a + .9) & (x < b - .9) & (y > py - 4) & (z > lo + .9) & (z < hi - .9)
    c[rock] = srgb(30, 30, 31)
    r[rock] = .4
    col[k], rough[k], h[k] = c, r, hh
    aoe[k] = .8
    k = np.where(is_("red"))[0]
    rr = np.hypot(pos[k][:, 0] - L.TV[0], pos[k][:, 2] - L.TV[1])
    end = nrm[k][:, 1] > .7
    col[k[end & (rr < 3.3)]] = srgb(176, 44, 40)
    col[k[end & (rr < 1.5)]] = srgb(8, 8, 8)

    k = np.where(is_("rubber"))[0]
    col[k] *= (1 + .12 * noise(pos[k], .35, 21))[:, None]

    # ---- keys
    for name, row, kx, kv, wd in L.KEYS:
        k = np.where(obj == names.index("Key_" + name))[0]
        p, n = pos[k], nrm[k]
        tp = step(.6, .85, n[:, 2]) * (p[:, 2] > L.KEY_TOP - 2.5)
        gn = noise(p, .25, 7) * .6 + noise(p, .1, 8) * .4
        c = srgb(*KEY) * (1 + .06 * gn + .03 * noise(p, 5, 9))[:, None]
        r = .5 + .05 * gn - .1 * tp
        hh = .008 * gn
        if name != "SPACE" and tp.any():
            tx, ty = p[tp > .5, 0], p[tp > .5, 1]
            hx, hv, cv = np.abs(tx).max(), (ty.max() - ty.min()) / 2, (ty.max() + ty.min()) / 2
            rr = np.minimum((p[:, 0] / hx) ** 2 + ((p[:, 1] - cv) / hv) ** 2, 1)
            hh -= L.DISH * (1 - rr) ** 2 * tp
        kd = key_decal(name, wd)
        v = sample(kd.mask(), kd, p[:, 0], p[:, 1]) * tp
        c = mix(c, sample(kd.rgb(), kd, p[:, 0], p[:, 1]), v * (v > .01))
        c *= (.45 + .55 * step(-1.5, 3.0, p[:, 2]))[:, None]
        col[k], rough[k], h[k] = c, r + .1 * v, hh
        aoe[k] = .3 * (1 - v)
    return col, rough, metal, h, aoe


def dilate(img, mask, n):
    img, mask = img.copy(), mask.copy()
    for _ in range(n):
        for ax, s in ((0, 1), (0, -1), (1, 1), (1, -1)):
            m = np.roll(mask, s, ax) & ~mask
            img[m] = np.roll(img, s, ax)[m]
            mask |= m
    return img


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


def half(a):
    return (a[::2, ::2] + a[1::2, ::2] + a[::2, 1::2] + a[1::2, 1::2]) / 4


def main():
    t = dict(np.load(os.path.join(WORK, "tris.npz")))
    tid, bar = raster(t)
    mask = tid >= 0
    print("atlas fill %.0f%%" % (100 * mask.mean()))
    col, rough, metal, h, aoe = paint(t, tid[mask], bar[mask])

    def full(v, n=10):
        a = np.zeros((SIZE, SIZE) + v.shape[1:], np.float32)
        a[mask] = v
        return dilate(a, mask, n)

    # mm per texel, for slopes
    e1, e2 = t["pos"][:, 1] - t["pos"][:, 0], t["pos"][:, 2] - t["pos"][:, 0]
    u1, u2 = t["uv"][:, 1] - t["uv"][:, 0], t["uv"][:, 2] - t["uv"][:, 0]
    a3 = np.linalg.norm(np.cross(e1, e2), axis=1)
    a2 = np.abs(u1[:, 0] * u2[:, 1] - u1[:, 1] * u2[:, 0]) * SIZE ** 2
    mpt = np.sqrt(a3 / np.maximum(a2, 1e-9))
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
    out = os.path.join(HERE, "textures")
    sv = lambda a, n: Image.fromarray((np.clip(a, 0, 1) * 255 + .5).astype(np.uint8)).save(os.path.join(out, n))
    C = fill(C, dilate(mask.astype(np.float32), mask, 10) > 0)
    sv(C, "atari800xl_basecolor.png")
    sv(orm, "atari800xl_orm.png")
    sv(nm * .5 + .5, "atari800xl_normal.png")


main()
