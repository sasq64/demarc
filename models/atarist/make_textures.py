"""Paint the ST's atlas from the triangles and occlusion build_atarist.py dumped.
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
BOLD, REG, CN, BI = "texgyreheros-bold.otf", "texgyreheros-regular.otf", "texgyreheroscn-bold.otf", "texgyreheros-bolditalic.otf"
SIZE = 4096
srgb = lambda *c: np.array(c, np.float32) / 255

CASE, KEY, FKEY = (166, 168, 160), (216, 216, 205), (188, 189, 180)
WHITE, INK, LEGEND = (236, 236, 230), (24, 24, 26), (84, 86, 92)
SILVER, STEEL, BLUE = (196, 201, 203), (150, 156, 160), (28, 78, 170)
PAL = dict(
    well=(srgb(20, 20, 20), .8, 0), vent=(srgb(14, 14, 14), .8, 0), black=(srgb(17, 17, 18), .5, 0), rubber=(srgb(24, 24, 25), .85, 0),
    led=(srgb(30, 60, 24), .15, 0), dsub=(srgb(150, 152, 150), .35, 0), button=(srgb(*CASE), .5, 0), rocker=(srgb(205, 205, 196), .4, 0))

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


def arrow_glyph(c, x, y, d, col, s=1.0):
    f = {"^": lambda u, v: (v, u), "v": lambda u, v: (v, -u), ">": lambda u, v: (u, v), "<": lambda u, v: (-u, v)}[d]
    P = lambda u, v: (x + s * f(u, v)[0], y + s * f(u, v)[1])
    c.line([P(-1.9, 0), P(1.2, 0)], .5 * s, col)
    c.line([P(.2, 1.3), P(1.8, 0), P(.2, -1.3)], .5 * s, col)


def top_box(outline):
    """The flat top of a cap, in its node's (x, v): left, right, front, rear."""
    xs, vs = [p[0] for p in outline], [p[1] for p in outline]
    return min(xs) + 2.7, max(xs) - 2.7, min(vs) + 3.6, max(vs) - 1.5


def key_decal(name, outline):
    xs, vs = [p[0] for p in outline], [p[1] for p in outline]
    c = Canvas(min(xs), max(xs), min(vs), max(vs), 24, KEY)
    x0, x1, v0, v1 = top_box(outline)
    kind = L.LEGENDS[name]
    lx, top = x0 + 1.5, v1 - 1.4  # the upper left corner of what is printed
    if name == "RETURN":
        lx, top = -1.25 * L.U + 2.7 + 1.9, -L.U / 2 - 1.5 - 2.4
        c.text("Return", lx, top - 2.4, 2.4, LEGEND, "l", BOLD)
    elif kind[0] == "letter":
        c.text(kind[1], lx + .2, top - 4.6, 4.4, LEGEND, "l", BOLD)
    elif kind[0] == "one":
        g = kind[1]
        if g == "*":
            star(c, lx + 1.6, top - 2.6, 1.9)
        elif g == "-":
            c.line([(lx, top - 2.6), (lx + 3.4, top - 2.6)], .6, LEGEND)
        elif g == "+":
            c.line([(lx, top - 2.6), (lx + 3.6, top - 2.6)], .6, LEGEND)
            c.line([(lx + 1.8, top - .8), (lx + 1.8, top - 4.4)], .6, LEGEND)
        elif g == ".":
            c.disc(lx + 1.2, top - 6.5, .55, LEGEND)
        elif g == "/":
            c.line([(lx, top - 4.6), (lx + 2.6, top - .4)], .55, LEGEND)
        else:
            c.text(g, lx, top - 4.4, 4.2 if g.isdigit() else 3.8, LEGEND, "l", BOLD if g.isdigit() else REG, bold=0 if g.isdigit() else .04)
    elif kind[0] == "two":
        for g, y, cap in ((kind[1], top - 3.2, 3.0), (kind[2], top - 9.4, 3.2)):
            if g == "*":
                star(c, lx + 1.3, y + 1.5, 1.5)
            elif g == "¯":
                c.line([(lx - .2, y + 2.6), (lx + 3.2, y + 2.6)], .5, LEGEND)
            elif g == "_":
                c.line([(lx - .2, y + .2), (lx + 3.2, y + .2)], .5, LEGEND)
            elif g == "-":
                c.line([(lx + .2, y + 1.5), (lx + 2.6, y + 1.5)], .55, LEGEND)
            elif g == "`":
                c.line([(lx + .5, y + 3.0), (lx + 1.5, y + 1.6)], .55, LEGEND)
            elif g == "'":
                c.line([(lx + 1.3, y + 3.0), (lx + .7, y + 1.6)], .55, LEGEND)
            elif g == '"':
                for dx in (.4, 1.6):
                    c.line([(lx + dx + .3, y + 3.0), (lx + dx, y + 1.7)], .5, LEGEND)
            elif g in ".,:;":
                if g in ":;":
                    c.disc(lx + 1.0, y + 2.3, .5, LEGEND)
                c.disc(lx + 1.0, y + .5, .5, LEGEND)
                if g in ",;":
                    c.line([(lx + 1.2, y + .4), (lx + .6, y - .8)], .42, LEGEND)
            elif g in "<>":
                sg = 1 if g == "<" else -1
                c.line([(lx + 1.4 + sg * 1.3, y + 2.9), (lx + 1.4 - sg * 1.3, y + 1.5), (lx + 1.4 + sg * 1.3, y + .1)], .5, LEGEND)
            elif g == "^":
                c.line([(lx + .1, y + 1.4), (lx + 1.4, y + 3.0), (lx + 2.7, y + 1.4)], .5, LEGEND)
            elif g == "|":
                c.line([(lx + 1.0, y - .3), (lx + 1.0, y + 3.2)], .5, LEGEND)
            elif g == "\\":
                c.line([(lx + .2, y + 3.1), (lx + 2.0, y - .1)], .5, LEGEND)
            elif g == "/":
                c.line([(lx + .2, y - .1), (lx + 2.0, y + 3.1)], .5, LEGEND)
            elif g == "~":
                c.line([(lx, y + 1.2), (lx + .8, y + 1.9), (lx + 1.9, y + 1.2), (lx + 2.7, y + 1.9)], .5, LEGEND)
            else:
                c.text(g, lx, y, cap, LEGEND, "l", BOLD if g.isdigit() else REG, bold=0 if g.isdigit() else .05)
    elif kind[0] == "word":
        for i, t in enumerate(kind[1]):
            c.text(t, lx - .3, top - 2.5 - i * 3.3, 2.4, LEGEND, "l", BOLD, maxw=x1 - x0 - 1.6)
    elif kind[0] == "arrow":
        arrow_glyph(c, lx + 2.4, top - 2.6, kind[1], LEGEND)
    return c


def star(c, x, y, r):
    for i in range(3):
        t = math.radians(90 + 60 * i)
        c.line([(x - r * math.cos(t), y - r * math.sin(t)), (x + r * math.cos(t), y + r * math.sin(t))], .5, LEGEND)


def fkey_decal(name):
    h = (L.F_U[1] - L.F_U[0]) / 2
    c = Canvas(-L.F_W / 2 - L.F_SHEAR / 2 - 1, L.F_W / 2 + L.F_SHEAR / 2 + 1, -h, h, 24, FKEY)
    c.text(name, -L.F_W / 2 + L.F_SHEAR / 2 - L.F_SHEAR * .22 + 3.0, h - 6.3, 2.6, (240, 241, 236), "l", BOLD)
    return c


def badge_shape(m=0.0):
    (a0, a1), (b0, b1), u0, u1 = L.BADGE
    return [(a0 - m, u0 - m), (a1 + m, u0 - m), (b1 + m, u1 + m), (b0 - m, u1 + m)]


def badge_decal():
    """The label on the ledge, in the ledge's (x, u)."""
    (a0, a1), (b0, b1), u0, u1 = L.BADGE
    c = Canvas(a0 - 2, b1 + 2, u0 - 2, u1 + 2, 24, CASE)
    c.poly(badge_shape(), STEEL)
    k = (b0 - a0) / (u1 - u0)
    c.poly([(a0, u0), (L.BADGE_SPLIT, u0), (L.BADGE_SPLIT + k * (u1 - u0), u1), (b0, u1)], SILVER)
    y = u0 + 2.3
    fuji(c, a0 + 12.6, y, 5.6, (70, 84, 120))
    c.text("ATARI", a0 + 18.8, y, 5.5, BLUE, name=BOLD, track=.05, bold=.03)
    x = L.BADGE_SPLIT + 4.5
    x += c.text("1040", x, y, 5.5, (92, 98, 104), name=REG, track=.02) + .6
    x += c.text("ST", x, y, 5.5, (70, 76, 82), name=BI, bold=.08) + .5
    c.text("F", x, y + 3.2, 2.3, (70, 76, 82), name=BI)
    return c


def rear_decal():
    """Rear panel in (-x, z), as read from behind: the moulded names."""
    c = Canvas(-L.HW, L.HW, 0, 44, 16)
    T = lambda t, x, z=4.9, cap=1.8: c.text(t, -x, z, cap, WHITE, "c", REG, track=.2, bold=.03)
    for x, z, w, n in L.DSUB:
        T(n, x)
    for x, z, r, n in L.DIN:
        T(n, x)
    T("Power", sum(L.SWITCH[:2]) / 2)
    T("Power", sum(L.INLET[:2]) / 2)
    T("Reset", sum(L.RESET[:2]) / 2, 3.6, 1.6)
    T("On", L.SWITCH[0] - 4, 25.5, 1.6)
    T("Off", L.SWITCH[1] + 4, 25.5, 1.6)
    return c


def left_decal():
    """The wall with the MIDI sockets, in (-y, z) as read from the left."""
    c = Canvas(-L.DEPTH, 0, 0, 30, 16)
    (yo, z, ), (yi, _), r = L.MIDI
    c.text("Out", -yo - 13, 4.2, 2.0, WHITE, "c", REG, bold=.03)
    c.text("Midi", -(yo + yi) / 2, 4.2, 2.0, WHITE, "c", REG, bold=.03)
    c.text("In", -yi + 13, 4.2, 2.0, WHITE, "c", REG, bold=.03)
    return c


def under_decal():
    """Underside in (-x, y), so it reads right from below."""
    c = Canvas(-L.HW, L.HW, 0, L.DEPTH, 8, CASE)
    for x0, x1, y0, y1 in L.UNDER_SLOTS:
        x = x0
        while x < x1:
            c.line([(-x, y0), (-x - (y1 - y0), y1)], 1.6, (12, 12, 12))
            x += 5.5
    for x, y in ((-225, 12), (225, 12), (-225, 280), (225, 280), (0, 10), (-110, 160), (110, 160), (0, 283)):
        c.disc(-x, y, 3.0, (70, 70, 66), 200)
    a, b, lo, hi = L.JOY_RECESS
    c.rect(-b, -a, lo, hi, (104, 105, 100))
    a, b, lo, hi = L.UNDER_LABEL
    c.rect(a, b, lo, hi, (158, 160, 160), 100)
    fuji(c, a + 9, hi - 15, 10, WHITE)
    c.text("ATARI", a + 17, hi - 14, 7.5, WHITE, name=BOLD, m=100)
    c.text("1040STF", a + 5, hi - 24, 3.0, WHITE, name=BOLD, m=100)
    c.text("ATARI CORP.   MADE IN TAIWAN", a + 5, hi - 31, 2.2, WHITE, name=REG, m=100)
    c.text("220-240V~   50Hz   0.5A", a + 75, hi - 9, 2.6, WHITE, name=BOLD, m=100)
    c.text("CAUTION", a + 60, hi - 18, 2.4, WHITE, name=BOLD, m=100)
    c.text("ATARI CORPORATION, SUNNYVALE, CA. 94086", a + 60, lo + 10, 2.2, WHITE, name=REG, m=100)
    c.text("SERIAL NUMBER", a + 60, lo + 4, 2.2, WHITE, name=REG, m=100)
    return c


def pins(p0, p1, rows, r=.55):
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
    body = obj == names.index("AtariST_Body")
    is_ = lambda n: (mat == mats.index(n)) & body
    for n, (c, r, m) in PAL.items():
        k = mat == mats.index(n)
        col[k], rough[k], metal[k] = c, r, m
    mix = lambda a, b, v: a * (1 - v[:, None]) + b * v[:, None]
    full = lambda c, n: np.broadcast_to(srgb(*c), (n, 3)).copy()
    ry = L.REAR_Y

    def plastic(p, base, amp, fine=.5):
        grain = .6 * noise(p, fine, 1) + .4 * noise(p, fine * .45, 2)
        blot = noise(p, 30, 3) + .5 * noise(p, 11, 4)
        return srgb(*base) * (1 + .015 * blot + 1.2 * grain * amp)[:, None], .55 + .04 * blot + .05 * grain, grain * amp

    # ---- case
    k = np.where(is_("case"))[0]
    p, n = pos[k], nrm[k]
    x, y, z = p[:, 0], p[:, 1], p[:, 2]
    c, r, hh = plastic(p, CASE, .02)
    # the ledge: label, the drive light's window, the moulded mark
    cs, sn = math.cos(L.LEDGE_TILT), math.sin(L.LEDGE_TILT)
    u, wv = (y - L.RIDGE_Y) * cs + (z - L.LEDGE_Z) * sn, (z - L.LEDGE_Z) * cs - (y - L.RIDGE_Y) * sn
    up = (np.abs(wv) < .4) & (n[:, 2] > .9) & (u > 0) & (y < L.GROOVE[0] + .1)
    bd = badge_decal()
    bm = Canvas(*bd.b, bd.D)
    bm.poly(badge_shape())
    inb = sample(bm.mask(.03), bm, x, u) * up
    c = mix(c, sample(bd.rgb(), bd, x, u), inb)
    r = r * (1 - inb) + .3 * inb
    edge = sample(bm.mask(.12), bm, x, u) * up
    hh = hh * (1 - inb) - .35 * edge
    lx, lu, ll, lw = L.LED_FLOPPY
    win = up & (np.abs(x - lx - (u - lu) * .6) < ll / 2 + .5) & (np.abs(u - lu) < lw / 2 + .4)
    c[win] = srgb(18, 16, 16)
    d = np.abs(x - L.ICON[0]) + np.abs(u - L.ICON[1])
    ic = up & (((d > 3.2) & (d < 4.0)) | ((d < 1.6) & (d > 1.0)))
    hh += .15 * ic
    c *= (1 + .05 * ic)[:, None]
    # the deck: the power light's window
    lx, lv, ll, lw = L.LED_POWER
    v = y / math.cos(L.TILT)
    win = (n[:, 2] > .9) & (y < L.RIDGE_Y) & (np.abs(x - lx - (v - lv) * .6) < ll / 2 + .5) & (np.abs(v - lv) < lw / 2 + .4)
    c[win] = srgb(18, 16, 16)
    # rear: the slats' ends, and the names under the sockets
    rearf = (n[:, 1] > .7) & (y > ry - .5)
    xa = L.VENT[0]
    ph = ((x - L.DEPTH - (xa - L.DEPTH - (xa - L.DEPTH) % L.VENT_PITCH)) / L.VENT_PITCH) % 1
    zt = L.ROUND[2][1] - L.VENT_DEPTH
    rib = rearf * (np.abs(x) < L.VENT[1]) * step(zt - L.REAR_RIBS - 1.5, zt - L.REAR_RIBS + 1, z) * (y > L.DEPTH - .5)
    saw = np.minimum(ph / .78, (1 - ph) / .22)
    hh -= 1.3 * rib * (1 - saw)
    c *= (1 - .45 * rib * (1 - saw) ** 2)[:, None]
    rd = rear_decal()
    m = sample(rd.mask(.02), rd, -x, z) * rearf * (y < ry + .5)
    ld = left_decal()
    m += sample(ld.mask(.02), ld, -y, z) * (n[:, 0] < -.7) * (x > -L.HW + 3)
    hh += .14 * m
    c *= (1 + .07 * m)[:, None]
    # right end: the moulded disk mark
    dy, dz = np.abs(y - L.DRIVE_ICON[0]), np.abs(z - L.DRIVE_ICON[1])
    ic = (n[:, 0] > .7) & (x > L.HW - .5) & (np.maximum(dy, dz) < 3.2) & ((np.maximum(dy, dz) > 2.5) | ((dz < .5) & (dy < 1.6)))
    hh += .15 * ic
    c *= (1 + .05 * ic)[:, None]
    # underside
    un = np.where((n[:, 2] < -.7) & (z < L.BOTTOM_Z + .5))[0]
    ud = under_decal()
    um = sample(ud.mask(), ud, -x[un], y[un])
    c[un] = sample(ud.rgb(), ud, -x[un], y[un]) * (c[un] / srgb(*CASE))
    hole = np.all(c[un] < .2, axis=1)
    hh[un] -= .6 * hole + .35 * (um > .7)
    col[k], rough[k], h[k] = c, r, hh

    # ---- the key wells' walls: the case's plastic, going dark towards the floor
    k = np.where(is_("well") & (pos[:, 1] < L.RIDGE_Y) & (pos[:, 0] < L.KB_HW - 3))[0]
    p, n = pos[k], nrm[k]
    d = L.deck(p[:, 1]) - p[:, 2]
    wall = (n[:, 2] * math.cos(L.TILT) - n[:, 1] * math.sin(L.TILT)) < .5
    c, r, hh = plastic(p, CASE, .015)
    c = mix(c * .95, full((36, 36, 34), len(k)), np.maximum(.85 * step(1.2, 6.0, d), 1 - wall))
    col[k], rough[k] = c, np.where(wall, r, .8)
    aoe[k] = .6

    k = np.where(is_("slat"))[0]
    p, n = pos[k], nrm[k]
    c, r, hh = plastic(p, CASE, .015)
    wall = n[:, 2] < .5
    dk = .6 * step(L.H - 2.3, L.H - 2.95, p[:, 2]) * wall * (p[:, 1] < L.ROUND[0][0])
    c = mix(c, full((30, 30, 29), len(k)), dk)
    col[k], rough[k], h[k] = c, r, hh * (1 - wall)
    aoe[k] = .12

    # ---- sockets
    k = np.where(is_("black"))[0]
    p, n = pos[k], nrm[k]
    x, y, z = p[:, 0], p[:, 1], p[:, 2]
    c, r, hh = full((17, 17, 18), len(k)), np.full(len(k), .5, np.float32), np.zeros(len(k), np.float32)
    silver = srgb(170, 168, 160)
    rearf = n[:, 1] > .7
    for sx, sz, sr, _ in L.DIN:
        rr = np.hypot(x - sx, z - sz)
        f = rearf & (rr < sr + .5)
        c[f & (rr > sr * .84)] = srgb(34, 34, 35)
        for ring, cnt, a0, a1 in ((.6, 8, -160, -20), (.28, 5, -150, -30)):
            for i in range(cnt):
                a = math.radians(a0 + (a1 - a0) * i / (cnt - 1))
                hole = f & (np.hypot(x - sx - sr * ring * math.cos(a), z - sz - sr * ring * math.sin(a)) < .6)
                c[hole] = srgb(3, 3, 3)
        c[f & (np.abs(x - sx) < 1.2) & (z - sz > sr * .55) & (rr < sr * .84)] = srgb(40, 40, 41)
    a, b, lo, hi = L.INLET
    f = rearf & (x > a) & (x < b) & (y < ry - 8)
    for i, dz in ((1, 2.5), (2, -1.5), (3, 2.5)):
        c[f & (np.abs(x - a - (b - a) * i / 4) < 1.0) & (np.abs(z - (lo + hi) / 2 - dz * 0 - (dz - 1)) < 2.8)] = silver
    wallx = -L.HW + L.PORTS_L[3]
    for my, mz in L.MIDI[:2]:
        rr = np.hypot(y - my, z - mz)
        f = (n[:, 0] < -.7) & (rr < L.MIDI[2] + .5) & (x < wallx + 3)
        c[f & (rr > L.MIDI[2] * .84)] = srgb(34, 34, 35)
        for i in range(5):
            a = math.radians(-180 + 45 * i)
            c[f & (np.hypot(y - my - 4.6 * math.cos(a), z - mz - 4.6 * math.sin(a)) < .7)] = srgb(3, 3, 3)
    y0, y1, z0, z1, dp = L.CART
    f = (n[:, 0] < -.7) & (x > wallx + dp - 1) & (y > y0) & (y < y1)
    zm = (z0 + z1) / 2
    c[f] = srgb(70, 70, 68)
    c[f & (y > y0 + 4) & (y < y1 - 4) & (np.abs(z - zm) < 4.6)] = srgb(15, 15, 16)
    pm = pins(y0 + 6.5, y1 - 6.5, ((20, zm + 1.7, 0), (20, zm - 1.7, 0)), .5)(y, z) & f
    c[pm] = srgb(176, 150, 78)
    col[k], rough[k], h[k] = c, r, hh
    aoe[k] = .8

    k = np.where(is_("dsub"))[0]
    p, n = pos[k], nrm[k]
    x, z = p[:, 0], p[:, 2]
    c = full(CASE, len(k)) * .8
    fl = n[:, 1] > .7
    for i, (sx, sz, wd, _) in enumerate(L.DSUB):
        f = fl & (np.abs(x - sx) < wd / 2 + .5)
        hw = wd / 2 - 7.0
        c[f] = srgb(168, 170, 166)
        ins = np.abs(x - sx) < hw - (1.6 * (z < sz)) - np.clip((sz - z) * .3, 0, 1)
        shell = f & (np.abs(x - sx) < hw + 1.2) & (np.abs(z - sz) < 5.2)
        c[shell] = srgb(142, 144, 142)
        inner = f & ins & (np.abs(z - sz) < 4.0)
        c[inner] = srgb(196, 196, 190) if i == 0 else srgb(22, 22, 24)
        n1 = 13 if wd > 50 else 10
        pm = pins(sx - hw + 2.6, sx + hw - 2.6, ((n1, sz + 1.45, 0), (n1 - 1, sz - 1.45, 1.38 * (2 * hw - 5.2) / (2 * (n1 - 1)) * 2 / 2.76)), .5)(x, z) & inner
        c[pm] = srgb(176, 150, 78) if i == 0 else srgb(4, 4, 4)
        for s in (-1, 1):
            rr = np.hypot(x - sx - s * (wd / 2 - 3.2), z - sz)
            c[f & (rr < 2.6)] = srgb(120, 122, 120)
            c[f & (rr < 1.4)] = srgb(60, 60, 60)
    col[k] = c
    rough[k] = .4
    aoe[k] = .6

    k = np.where(is_("button"))[0]
    col[k] = srgb(226, 226, 220)
    k = np.where(obj == names.index("Button_Eject"))[0]
    col[k], rough[k], h[k] = plastic(pos[k], CASE, .015)
    k = np.where(obj == names.index("LED_Floppy"))[0]
    col[k] = srgb(42, 10, 8)
    k = np.where(is_("rubber"))[0]
    col[k] *= (1 + .12 * noise(pos[k], .35, 21))[:, None]

    # ---- keys
    for name, row, kx, kv, outline in L.KEYS:
        k = np.where(obj == names.index("Key_" + name))[0]
        p, n = pos[k], nrm[k]
        tp = step(.6, .85, n[:, 2]) * (p[:, 2] > L.KEY_TOP - 3.5)
        gn = noise(p, .25, 7) * .6 + noise(p, .1, 8) * .4
        c = srgb(*KEY) * (1 + .03 * gn + .015 * noise(p, 5, 9))[:, None]
        r = .52 + .05 * gn
        hh = .006 * gn
        x0, x1, v0, v1 = top_box(outline)
        if name not in ("SPACE", "RETURN"):
            hh -= L.DISH * np.clip(1 - ((p[:, 0] - (x0 + x1) / 2) / ((x1 - x0) / 2)) ** 2, 0, 1) * tp
        kd = key_decal(name, outline)
        v = sample(kd.mask(), kd, p[:, 0], p[:, 1]) * tp
        c = mix(c, sample(kd.rgb(), kd, p[:, 0], p[:, 1]), v * (v > .01))
        c *= (.62 + .38 * step(-1.0, 3.0, p[:, 2]))[:, None]
        col[k], rough[k], h[k] = c, r, hh
        aoe[k] = .3 * (1 - v)
    for name, kx, ku in L.FKEYS:
        k = np.where(obj == names.index("Key_" + name))[0]
        p, n = pos[k], nrm[k]
        tp = n[:, 2] > .8
        gn = noise(p, .25, 7) * .6 + noise(p, .1, 8) * .4
        c = srgb(*FKEY) * (1 + .03 * gn)[:, None]
        kd = fkey_decal(name)
        v = sample(kd.mask(), kd, p[:, 0], p[:, 1]) * tp
        c = mix(c, sample(kd.rgb(), kd, p[:, 0], p[:, 1]), v * (v > .01))
        c *= (.55 + .45 * step(-1.2, .2, p[:, 2]))[:, None]
        col[k], rough[k], h[k] = c, .5 + .05 * gn, .006 * gn + .1 * v
        aoe[k] = .3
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
    sv(C, "atarist_basecolor.png")
    sv(orm, "atarist_orm.png")
    sv(nm * .5 + .5, "atarist_normal.png")


main()
