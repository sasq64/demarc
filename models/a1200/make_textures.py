"""Paint the A1200 atlas from the triangles and occlusion build_a1200.py dumped.
  python3 make_textures.py <workdir>"""

import os
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

import layout as L

HERE = os.path.dirname(os.path.abspath(__file__))
WORK = sys.argv[1]
SIZE = 4096
D = 32  # decal pixels per mm
srgb = lambda *c: np.array(c, np.float32) / 255
FONTS = dict(reg="texgyreheros-regular.otf", bold="texgyreheros-bold.otf", ital="texgyreheros-bolditalic.otf",
             cond="texgyreheroscn-bold.otf", serif="texgyretermes-bolditalic.otf", garamond="EBGaramond.ttf")

CASE, LIGHT, DARK = srgb(209, 205, 196), srgb(224, 219, 203), srgb(134, 128, 108)
INK = srgb(13, 13, 16)
PAL = dict(
    well=(srgb(30, 28, 25), .8, 0), black=(srgb(17, 17, 18), .55, 0), steel=(srgb(168, 164, 154), .42, .7),
    shell=(srgb(186, 183, 176), .33, .85), pins=(srgb(205, 200, 185), .3, .9), blue=(srgb(22, 38, 122), .45, 0),
    red=(srgb(150, 22, 20), .45, 0), white=(srgb(222, 220, 212), .45, 0), yellow=(srgb(214, 182, 30), .45, 0),
    brown=(srgb(70, 44, 36), .5, 0), foot=(srgb(222, 212, 184), .75, 0), ledwin=(srgb(150, 146, 138), .6, 0),
    led=(srgb(58, 58, 56), .22, 0))


# ---------------------------------------------------------------- decals

def font(name, mm):
    """Size giving capitals mm high."""
    f = ImageFont.truetype(os.path.join(HERE, "fonts", FONTS[name]), 1000)
    b = f.getbbox("H", anchor="ls")
    return f.font_variant(size=1000 * mm * D / -b[1])


class Canvas:
    """Greyscale mask addressed in mm, y up."""

    def __init__(s, x0, x1, y0, y1):
        s.b = (x0, x1, y0, y1)
        s.im = Image.new("L", (int((x1 - x0) * D), int((y1 - y0) * D)), 0)
        s.d = ImageDraw.Draw(s.im)

    def p(s, x, y):
        return ((x - s.b[0]) * D, (s.b[3] - y) * D)

    def text(s, t, x, y, cap, f="reg", at="l", width=None, bold=0.0, fill=255):
        """Baseline at y; x is where the ink starts, has its middle or ends."""
        ft = font(f, cap)
        b = ft.getbbox(t, anchor="ls")
        tmp = Image.new("L", (b[2] - b[0] + 40, b[3] - b[1] + 40), 0)
        ImageDraw.Draw(tmp).text((20 - b[0], 20 - b[1]), t, font=ft, fill=255, anchor="ls", stroke_width=bold * D)
        w = b[2] - b[0]
        if width:
            k = width * D / w
            tmp = tmp.resize((round(tmp.width * k), tmp.height), Image.LANCZOS)
            w = width * D
        px, py = s.p(x, y)
        px -= dict(l=0, m=w / 2, r=w)[at] + 20 * (tmp.width / (b[2] - b[0] + 40))
        s.im.paste(fill, (round(px), round(py + b[1] - 20)), tmp)

    def poly(s, pts, fill=255):
        s.d.polygon([s.p(*q) for q in pts], fill=fill)

    def line(s, pts, w, fill=255, cap=True):
        q = [s.p(*a) for a in pts]
        s.d.line(q, fill=fill, width=max(1, round(w * D)), joint="curve")
        r = w * D / 2
        for a in (q[0], q[-1]) if cap else ():
            s.d.ellipse((a[0] - r, a[1] - r, a[0] + r, a[1] + r), fill=fill)

    def box(s, x0, x1, y0, y1, w):
        s.line([(x0, y0), (x1, y0), (x1, y1), (x0, y1), (x0, y0)], w)

    def rect(s, x0, x1, y0, y1, fill=255):
        s.d.rectangle((*s.p(min(x0, x1), max(y0, y1)), *s.p(max(x0, x1), min(y0, y1))), fill=fill)

    def disc(s, x, y, r, fill=255):
        a, b = s.p(x, y)
        s.d.ellipse((a - r * D, b - r * D, a + r * D, b + r * D), fill=fill)

    def arr(s, blur=0):
        return np.asarray(s.im.filter(ImageFilter.GaussianBlur(blur * D)) if blur else s.im, np.float32) / 255


def sample(a, box, x, y):
    x0, x1, y0, y1 = box
    u = np.clip((x - x0) * D - .5, 0, a.shape[1] - 1.01)
    v = np.clip((y1 - y) * D - .5, 0, a.shape[0] - 1.01)
    iu, iv = u.astype(int), v.astype(int)
    fu, fv = u - iu, v - iv
    if a.ndim == 3:
        fu, fv = fu[:, None], fv[:, None]
    return (a[iv, iu] * (1 - fu) + a[iv, iu + 1] * fu) * (1 - fv) + (a[iv + 1, iu] * (1 - fu) + a[iv + 1, iu + 1] * fu) * fv


def cbm_logo(c, x0, x1, y0, y1, fill=255, hole=0):
    """The C= mark in a box."""
    r = (y1 - y0) / 2
    cx, cy = x0 + r, (y0 + y1) / 2
    e = x0 + (x1 - x0) * .63
    c.disc(cx, cy, r, fill)
    c.disc(cx, cy, r * .5, hole)
    c.poly([(e, y1 + 1), (cx + r + 1, y1 + 1), (cx + r + 1, y0 - 1), (e, y0 - 1)], hole)
    g, t = r * .03, r * .46
    for s in (1, -1):
        c.poly([(e, cy + s * g), (e, cy + s * t), (x1, cy + s * t), (x1 - t * .95, cy + s * g)], fill)


A_ = [(73, 8.5), (75.5, 9.3), (78, 12), (82, 18.2), (87.6, 27), (88.9, 28.1), (90.5, 28.1), (90.7, 27), (91.1, 12), (91.9, 9.7), (93.6, 8.5),
      (84, 8.5), (85.9, 9.3), (86.7, 11.5), (86.9, 15), (81.2, 15), (79, 11.6), (79.2, 9.6), (81.2, 8.5)]
A_HOLE = [(82.2, 16.4), (86.9, 16.4), (87.0, 23.7)]
M_ = [(94.5, 8.5), (96.5, 9.4), (98, 12), (102.2, 25), (101.3, 26.4), (99.7, 27.4), (107.4, 27.4), (107.7, 15), (115.6, 27.4), (121.8, 27.4),
      (120.1, 25.6), (116.2, 12), (116.4, 9.8), (118.5, 8.5), (108.6, 8.5), (110.6, 9.5), (111.7, 12), (114.9, 23.3), (105.6, 9.6), (104.2, 8.6),
      (103.2, 9.4), (102.8, 22.8), (99.1, 12.2), (99.4, 9.8), (101.9, 8.5)]
I_ = [(120, 8.5), (121.8, 9.4), (123.1, 12), (127.2, 25.3), (126.5, 26.6), (125, 27.4), (134.2, 27.4), (132.3, 25.5), (127.6, 12), (127.9, 9.8), (130, 8.5)]
G_ = [(152.6, 27.4), (149, 27.9), (143, 26.6), (138, 23.8), (134.5, 19.9), (132.8, 16), (132.6, 13), (133.8, 10.5), (137, 8.8), (142, 8.1), (146.5, 8.7),
      (148.8, 9.7), (149.2, 11.3), (150.4, 15.2), (152.3, 16.4), (143.2, 16.4), (145.2, 15.2), (144, 10.8), (143, 9.3), (141, 8.9), (138.5, 10), (137.3, 12.5),
      (137.3, 15), (138.6, 19), (141, 22.8), (144.5, 25.7), (147.6, 26.5), (149.7, 26.1), (150.2, 24.4), (150.1, 22.9), (151, 22.4), (151.7, 23.3)]


def soften(p, n=2):
    """Round a polygon's gentle bends, keeping its corners."""
    for _ in range(n):
        out = []
        for i in range(len(p)):
            a, b, c = (np.array(p[(i + k) % len(p)], float) for k in (-1, 0, 1))
            u, v = b - a, c - b
            if u @ v < .55 * np.linalg.norm(u) * np.linalg.norm(v):
                out.append(tuple(b))
            else:
                out += [tuple(b - u * .25), tuple(b + v * .25)]
        p = out
    return p


def deck_decal():
    """Relief of the engraved name and the raised LED labels."""
    b = (66, 194, 4, 33)
    g, r = Canvas(*b), Canvas(*b)
    for p in (A_, M_, I_, G_, [(x + 76.6, y) for x, y in A_]):
        g.poly(soften(p))
    for dx in (0, 76.6):
        g.poly([(x + dx, y) for x, y in A_HOLE], 0)
    for t, y in L.LED_NAMES:
        r.text(t, 177.6, y - 1.45, 2.8, width=11.6 if "W" in t else 11.0 if t[0] == "H" else 10.3)
    return b, g.arr(.17), r.arr(.1)


def badge_decal():
    x0, x1, y0, y1 = L.BADGE
    b = (x0 - 1, x1 + 1, y0 - 1, y1 + 1)
    c, e = Canvas(*b), Canvas(*b)
    c.text("Commodore", -208.6, 45.3, 3.15, "bold", width=28.8, bold=.05)
    c.line([(-211.1, 44.15), (-177.2, 44.2)], .22)
    c.text("A1200", -201.9, 38.95, 4.1, "garamond", width=14.6, bold=.03)
    cbm_logo(e, -223.1, -212.6, 38.7, 48.8)
    return b, c.arr(), e.arr(.06), e.arr()


def key_top(t, name, row, w, leg):
    """A key's legend, placed from its rear left corner."""
    hw = w * L.U / 2 - .42 - 3.0
    x0, y1 = -hw, L.CAP_Y[1]
    k, *a = leg

    def arrow(x, y, d, n, sw=.45, hl=1.75, hh=1.25):
        """From x, y pointing d, n long, in its middle."""
        q = lambda u, v: {"l": (x - u, y + v), "r": (x + u, y + v), "u": (x + v, y + u), "d": (x + v, y - u)}[d]
        t.line([q(-n / 2, 0), q(n / 2 - hl + .1, 0)], sw, cap=False)
        t.poly([q(n / 2, 0), q(n / 2 - hl, hh), q(n / 2 - hl, -hh)])

    if k == "big":
        cap = 4.35 if a[0].isalpha() else 3.95
        t.text(a[0], x0 + (.98 if a[0] in "BDEFHKLMNPR" else 2.3 if a[0] == "I" else 1.45 if a[0].isalpha() else 1.75), y1 - 2.9 - cap, cap, bold=.06)
    elif k == "num":
        top, low = a
        if top == "_":
            t.line([(x0 + 1.5, y1 - 3.7), (x0 + 6.0, y1 - 3.7)], .42, cap=False)
            t.line([(x0 + 1.5, y1 - 10.4), (x0 + 4.1, y1 - 10.4)], .42, cap=False)
            return
        cap = {"~": 3.6, "*": 3.6}.get(top, 2.95)
        base = {"<": 5.2, ">": 5.2, "+": 5.0}.get(top, 1.9 + cap)
        if top == "~":
            t.text("~", x0 + 1.0, y1 - 5.6, 5.2, "bold")
            t.text("`", x0 + 1.4, y1 - 13.3, 4.3, "bold")
            return
        f = "bold" if top in "!\"" else "reg"
        t.text(top, x0 + 1.8, y1 - base, cap, f, bold=.05)
        t.text(low, x0 + 1.8, y1 - 12.4, 3.0 if low not in ",.;" else 3.6, bold=.06)
    elif k == "word":
        t.text(a[0], x0 + .75, y1 - 4.3, 2.3, "bold")
    elif k == "caps":
        t.text("Caps", x0 + 1.3, y1 - 8.55, 2.35, "bold")
        t.text("Lock", x0 + 1.3, y1 - 12.45, 2.35, "bold")
    elif k == "sign":
        c = a[0]
        if c == "-":
            t.line([(x0 + 1.3, y1 - 3.8), (x0 + 3.4, y1 - 3.8)], .45, cap=False)
        elif c == "+":
            t.line([(x0 + 1.2, y1 - 4.1), (x0 + 3.5, y1 - 4.1)], .42, cap=False)
            t.line([(x0 + 2.35, y1 - 2.95), (x0 + 2.35, y1 - 5.25)], .42, cap=False)
        else:
            t.text(c, x0 + 1.7, y1 - (6.1 if c == "*" else 5.4), 5.0 if c == "*" else 3.2, "bold" if c == "*" else "reg", bold=.06)
    elif k == "dot":
        t.rect(x0 + 1.75, x0 + 2.6, y1 - 4.85, y1 - 4.0)
    elif k == "arrow":
        d = a[0]
        if d in "lr":
            arrow(x0 + 4.4, y1 - 3.9, d, 5.7)
        else:
            arrow(x0 + 2.6, y1 - 6.2, d, 6.0)
    elif k == "tab":
        for d, y in (("l", y1 - 4.0), ("r", y1 - 11.6)):
            arrow(x0 + 4.1, y, d, 5.2, .42, 1.7, 1.2)
            e = x0 + (1.25 if d == "l" else 6.95)
            t.line([(e, y - 1.45), (e, y + 1.45)], .5, cap=False)
    elif k == "shift":
        x, y = x0 + 4.4, y1 - 4.9
        p = [(0, 2.55), (2.5, -.05), (1.0, -.05), (1.0, -2.35), (-1.0, -2.35), (-1.0, -.05), (-2.5, -.05), (0, 2.55), (1.2, 1.3)]
        t.line([(x + u, y + v) for u, v in p], .62)
    elif k == "return":
        t.line([(3.1, -4.1), (3.1, -18.7), (-.8, -18.7)], 1.1, cap=False)
        t.poly([(-2.8, -18.7), (-.4, -16.8), (-.4, -20.6)])
    elif k == "enter":
        for i, c in enumerate("Enter"):
            t.text(c, x0 + 2.1, y1 - 5.0 - 3.6 * i, 2.5, "bold", "m")
    elif k == "amiga":
        t.text("A", x0 + 1.5, y1 - 7.4, 5.1, "serif", width=5.7, bold=.09 if a[0] else .14)
        if not a[0]:
            t.text("A", x0 + 1.72, y1 - 7.3, 4.9, "serif", width=5.3, bold=-.0, fill=0)
            t.text("A", x0 + 1.72, y1 - 7.3, 4.9, "serif", width=5.3, bold=-.0, fill=0)


def key_front(f, row, leg):
    z = L.CAP_Z[row][0] - 3.5
    if leg in ("up", "down", "left", "right"):
        q = {"up": lambda u, v: (v, z + u), "down": lambda u, v: (v, z - u), "left": lambda u, v: (-u, z + v), "right": lambda u, v: (u, z + v)}[leg]
        n = 2.0 if leg in ("up", "down") else 2.8
        f.line([q(-n, 0), q(n - 1.4, 0)], .45, cap=False)
        f.poly([q(n, 0), q(n - 1.7, 1.2), q(n - 1.7, -1.2)])
    else:
        f.text(leg, .5, z - 1.2, 2.35, "ital", "m")


UB = (-236, 236, -118, 90)


def under_decal():
    """Underside in (-x, y), the way it is read: relief and dirt lines."""
    global D
    keep, D = D, 12
    s, o, m = Canvas(*UB), Canvas(*UB), Canvas(*UB)
    for x in L.VENTS:
        s.line([(-x, -106.4), (-x, -112.4)], 4.0)
    for x in L.CLIPS:
        s.rect(-x - 5.6, -x + 5.6, -109.4, -104.5)
        o.box(-x - 5.4, -x + 5.4, -114.4, -104.5, .4)
    for x, y in (*L.SCREWS, *L.HOLES):
        s.disc(-x, y, 3.3)
        m.disc(-x, y, 2.3)
        m.line([(-x - 1.2, y), (-x + 1.2, y)], .6, 0)
        m.line([(-x, y - 1.2), (-x, y + 1.2)], .6, 0)
    for x, y in ((157.8, 1.2), (126.8, 1.2), (-.9, -77.5)):
        s.disc(-x, y, 1.0)
    x0, x1, y0, y1 = L.TRAPDOOR
    o.box(-x1, -x0, y0, y1, .45)
    o.rect(-x1 - .3, -x1 + 4.2, -58.0, -39.2)
    for x, y in L.FEET:
        o.disc(-x, y, 6.9)
    r = s.arr(), o.arr(), m.arr(), D
    D = keep
    return r


def label_decal():
    x0, x1, y0, y1 = L.LABEL
    sx0, sx1, sy0, sy1 = L.STICKER
    b = (-30, 30, 9, 67)
    ink, foil, paper = Canvas(*b), Canvas(*b), Canvas(*b)
    foil.d.rounded_rectangle((*foil.p(x0, y1), *foil.p(x1, y0)), .8 * D, fill=255)
    paper.d.rounded_rectangle((*paper.p(sx0, sy1), *paper.p(sx1, sy0)), 1.8 * D, fill=255)
    w = x1 - x0
    X = lambda u: x0 + u * w / 1310
    Y = lambda v: y1 - v * (y1 - y0) / 995
    cbm_logo(ink, X(253), X(380), Y(135), Y(30))
    ink.text("Commodore", X(425), Y(118), 2.75, "bold", width=w * .485)
    rows = (("MODEL A1200 ID. NO. 530311", 243, "bold", 1.75, 110, 1200), ("POWER   5vDC 3.0A    12vDC 500mA    -12vDC 100mA", 352, "cond", 1.8, 38, 1275),
            ("MADE  IN  THE  PHILIPPINES", 531, "bold", 1.8, 140, 1175), ("Funkentst\u00f6rt  nach     DBP-VFG  1046/1984", 607, "cond", 1.75, 33, 1275),
            ("ATTEMPTED REPAIR BY", 854, "cond", 1.7, 382, 945), ("UNAUTHORIZED PERSONS", 912, "cond", 1.7, 350, 962), ("VOIDS WARRANTY", 970, "cond", 1.7, 435, 875))
    for t, v, f, cap, a, e in rows:
        ink.text(t, X(a), Y(v), cap, f, width=(e - a) * w / 1310)
    for v in (150, 257, 364, 541, 627, 783):
        ink.line([(x0, Y(v)), (x1, Y(v))], .13)
    # The sticker is read the other way up
    st = Canvas(*b)

    def turned(t, x0, x1, y, cap):
        r = Canvas(-(x1 - x0) / 2 - 1, (x1 - x0) / 2 + 1, -2, 2)
        r.text(t, 0, -cap / 2, cap, at="m", width=x1 - x0)
        px, py = st.p((x0 + x1) / 2 - (x1 - x0) / 2 - 1, y + 2)
        st.im.paste(255, (int(px), int(py)), r.im.rotate(180))

    turned("851200000000012001", -12.2, 9.7, 62.2, 1.75)
    turned("UK", 17.1, 19.0, 59.4, 1.8)
    turned("A1200", 14.7, 19.6, 55.7, 1.8)
    rng = np.random.default_rng(1200)
    x = -15.5
    while x < 11.5:
        a, g = rng.choice((.24, .24, .5), 2)
        st.rect(x, x + a, 54.7, 60.4)
        x += a + g
    return b, np.maximum(ink.arr(), st.arr()), foil.arr(), paper.arr()


def rear_decal():
    """The rear wall in (-x, z)."""
    b = (-236, 236, -78, -44)
    e, o = Canvas(*b), Canvas(*b)
    for t, x, z in L.REAR_TEXT:
        e.text(t, -x, z - .85, 1.75, at="m", bold=.03)
    x0, x1, z0, z1 = L.BLANK
    o.box(-x1, -x0, z0, z1, .4)
    for z in (z0 + 4, z1 - 4):
        o.rect(-x0 - 1.4, -x0 + .1, z - 1.0, z + 1.0)
    o.line([(-x1 + 2.1, z0 + 5.6), (-x1 + 2.1, z1 - 4.2)], .5)
    return b, e.arr(.05), o.arr()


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
    body = (obj == names.index("A1200_Body")) | (obj == names.index("Button_Eject"))
    is_ = lambda n: mat == mats.index(n)
    mix = lambda a, b, v: a * (1 - v[:, None]) + b * v[:, None]
    for n, (c, r, m) in PAL.items():
        k = is_(n)
        col[k], rough[k], metal[k] = c, r, m

    # ---- case
    k = np.where(body & (is_("case") | is_("logo") | is_("label") | is_("groove") | is_("button")))[0]
    p, n = pos[k], nrm[k]
    x, y, z = p.T
    c = np.broadcast_to(CASE, (len(k), 3)).copy()
    grain = .6 * noise(p, .5, 1) + .4 * noise(p, .25, 2)
    blot = noise(p, 38, 3) + .5 * noise(p, 13, 4)
    c *= (1 + .009 * blot + .014 * grain)[:, None]
    r = .52 + .03 * blot + .11 * grain
    hh = grain * .017
    # Seams between the halves
    front = (y < -.5) & (np.abs(x) < 236.5)
    line = lambda d, a=.18, b=.42: 1 - step(a, b, np.abs(d))
    sm = line(z - L.SEAM_F) * front * (np.abs(n[:, 2]) < .8)
    zr = np.where(x > 0, np.interp(y, (86.8, 88.2, 116.8, 117.6), (L.SEAM_R, -39.6, -39.6, L.SEAM_R)), L.SEAM_R)
    out = (np.abs(x) > 239) | (y > 117) | (y < -2)
    sm = np.maximum(sm, line(z - zr) * (y > -3.5) * out * (np.abs(n[:, 2]) < .8))
    hh -= .4 * sm
    c *= (1 - .6 * sm)[:, None]
    # Name and labels
    b, eng, emb = deck_decal()
    u = np.where((z > -.6) & (n[:, 2] > .8) & (x > b[0]) & (x < b[1]) & (y > b[2]) & (y < b[3]))[0]
    e = sample(eng, b, x[u], y[u])
    m = sample(emb, b, x[u], y[u])
    hh[u] += -.6 * e + .4 * m
    c[u] *= (1 - .5 * e * (1 - e) - .4 * m * (1 - m))[:, None]
    # Groove floors
    g = is_("groove")[k] & (n[:, 2] > .8)
    yy = np.min([np.abs(y - q - .55) for q in L.GROOVES], 0)
    c[g] = CASE * srgb(214, 208, 196)
    ln = line(yy, .06, .2)[g]
    c[g] *= (1 - .12 * ln)[:, None]
    aoe[k[is_("groove")[k]]] = .12
    # Underneath
    s, o, sc, dd = under_decal()
    global D
    keep, D = D, dd
    u = np.where((n[:, 2] < -.7) & (((y < -98) & (z > -17)) | (z < L.floor(y) + 2)))[0]
    s, o, sc = (sample(a, UB, -x[u], y[u]) for a in (s, o, sc))
    D = keep
    o = o * (1 - s)
    hh[u] -= .9 * s + .35 * o - .5 * sc
    dim = 1 + 2.6 * step(-109.2, -108.6, y[u]) * (y[u] > -116)
    c[u] = mix(c[u] * (1 - .5 * o)[:, None], srgb(26, 24, 22) * dim[:, None], s)
    c[u] = mix(c[u], srgb(120, 118, 112), sc)
    for q, w_ in L.EAR_SCREWS:
        v = 1 - step(2.6, 2.9, np.hypot(x - q, y - w_))
        v *= n[:, 2] < -.5
        c, hh = mix(c, srgb(60, 57, 52), v), hh - .8 * v
        v = (np.hypot(x - q, y - w_) < 1.9) * (np.minimum(np.abs(x - q), np.abs(y - w_)) > .35) * (n[:, 2] < -.5)
        c = mix(c, srgb(130, 128, 122), v.astype(np.float32))
    # Labels underneath
    b, ink, foil, paper = label_decal()
    u = np.where((n[:, 2] < -.7) & (np.abs(x) < 30) & (y > b[2]) & (y < b[3]))[0]
    ink, foil, paper = (sample(a, b, -x[u], y[u]) for a in (ink, foil, paper))
    c[u] = mix(mix(c[u], srgb(178, 181, 186), foil), srgb(238, 238, 236), paper)
    c[u] = mix(c[u], INK, ink)
    r[u] = np.where(foil + paper > .5, .36, r[u])
    hh[u] = hh[u] * (1 - np.maximum(foil, paper)) + .06 * np.maximum(foil, paper)
    # Rear wall
    b, emb, o = rear_decal()
    u = np.where((n[:, 1] > .8) & (z < -46.8))[0]
    m, o = sample(emb, b, -x[u], z[u]), sample(o, b, -x[u], z[u])
    hh[u] += .2 * m - .4 * o
    c[u] *= (1 - .55 * o - .25 * m * (1 - m))[:, None]
    # Slightly polished front lip
    r -= .06 * step(-108, -118, y)
    col[k], rough[k], h[k] = c, r, hh

    # ---- well: the case's own thickness shows at the top of the walls
    k = np.where(is_("well"))[0]
    v = step(-3.6, -3.2, pos[k][:, 2])
    col[k] = mix(col[k], CASE * .9, v)

    # ---- badge
    k = np.where(is_("badge"))[0]
    b, ink, emb, sharp = badge_decal()
    p = pos[k]
    flat = nrm[k][:, 2] > .8
    v, e, s = (sample(a, b, p[:, 0], p[:, 1]) for a in (ink, emb, sharp))
    x0, x1, y0, y1 = L.BADGE
    edge = np.min([p[:, 0] - x0, x1 - p[:, 0], p[:, 1] - y0, y1 - p[:, 1]], 0)
    c = np.broadcast_to(srgb(200, 201, 198), (len(k), 3)) * (1 - .07 * s)[:, None]
    c = mix(c, srgb(20, 20, 44), v)
    c = c * (1 - .55 * step(.35, .1, edge))[:, None]
    c[~flat] = CASE * .7
    col[k], rough[k], metal[k] = c, .34, .15 * (1 - v) * flat
    h[k] = np.where(flat, .22 * e + .1 * step(.1, .5, edge), 0)

    # ---- connectors
    k = np.where(is_("black") & (nrm[:, 1] > .9) & (pos[:, 1] > L.REAR))[0]
    p = pos[k]
    for kind, x0, x1, _, _, rows in L.PORTS:
        if kind[-1] == "F":
            for num, dz in zip(rows, (1.42, -1.42)):
                q = (p[:, 0] - (x0 + x1) / 2) / 2.77 + (num - 1) / 2
                q = np.abs(q - np.clip(np.round(q), 0, num - 1)) * 2.77
                v = 1 - step(.5, .75, np.hypot(q, p[:, 2] + 62.5 - dz))
                col[k] *= (1 - .85 * v)[:, None]
                h[k] -= .4 * v
    col[k] += .035 * (col[k] > .05)
    k = np.where(is_("black") & (nrm[:, 1] > .9) & (pos[:, 1] < 83) & (pos[:, 0] < -200))[0]
    p = pos[k]
    for dx, dz in ((-4.2, 2.6), (4.2, 2.6), (-4.2, -2.6), (0, -2.6), (4.2, -2.6)):
        v = 1 - step(1.0, 1.3, np.hypot(p[:, 0] + 213.0 - dx, p[:, 2] + 58.6 - dz))
        col[k] += (.10 * v)[:, None]
    for n_ in ("red", "white", "yellow", "brown"):
        k = np.where(is_(n_))[0]
        d = np.min([np.abs(pos[k][:, 0] - q) for q in (*L.AUDIO_X, L.COMP_X, L.RF_X)], 0)
        rr = np.hypot(d, pos[k][:, 2] - L.RCA_Z)
        col[k] *= (1 - .95 * step(1.8, 1.6, rr))[:, None]

    # ---- keys
    rng = np.random.default_rng(12)
    for name, row, ku, wd, dark, leg, frt in L.KEYS:
        k = np.where(obj == names.index("Key_" + name))[0]
        p, n = pos[k], nrm[k]
        q = p + [ku * 19, row * 19, 0]
        tp = step(.72, .88, n[:, 2]) * (p[:, 2] > 3)
        gn = noise(q, .3, 7)
        c = (DARK if dark else LIGHT) * np.array([1, 1 - .004 * rng.random(), 1 - .035 * rng.random()], np.float32)
        c = c * (1 + .018 * gn * tp + .012 * noise(q, 9, 8))[:, None]
        r = .4 + .09 * tp + .05 * gn
        d2 = (p[:, 0] / (wd * 5)) ** 2 + ((p[:, 1] - 1.8) / 5) ** 2
        r -= .06 * tp * np.exp(-1.5 * d2)
        v = np.zeros(len(k), np.float32)
        hw = wd * L.U / 2
        if leg:
            t_ = Canvas(-hw, hw, -29, 10)
            key_top(t_, name, row, wd, leg)
            v = sample(t_.arr(), t_.b, p[:, 0], p[:, 1]) * (n[:, 2] > .7)
        if frt:
            f_ = Canvas(-hw, hw, -9, 13)
            key_front(f_, row, frt)
            v = np.maximum(v, sample(f_.arr(), f_.b, p[:, 0], p[:, 2]) * (n[:, 1] < -.5) * (n[:, 2] < .7))
        c = mix(c, INK * (1.25 if dark else 1), v * .96)
        if name == "KP_5":
            h[k] += .25 * (1 - step(.3, .7, np.hypot(p[:, 0], p[:, 1] + .6)))
        c *= (.72 + .28 * step(-6, -1, p[:, 2]))[:, None]
        col[k], rough[k] = c, r - .05 * v
        h[k] += .008 * gn * tp + .015 * v
        aoe[k] = .2 * (1 - v)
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
    for n in ("case", "logo", "label", "badge", "keylight", "keydark"):
        q = (t["mat"] == list(t["mats"]).index(n)) & (t["nrm"][:, 2] * (-1 if n == "label" else 1) > .9)
        print(n, "%.1f texels per mm" % (1 / np.median(mpt[q])))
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
    sv(C, "a1200_basecolor.png")
    sv(orm, "a1200_orm.png")
    sv(nm * .5 + .5, "a1200_normal.png")


main()
