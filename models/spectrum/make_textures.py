"""Paint the Spectrum's atlas from the triangles and occlusion build_spectrum.py dumped.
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
BOLD, REG = "texgyreheros-bold.otf", "texgyreheros-regular.otf"
SIZE = 4096
rng = np.random.default_rng(48)
srgb = lambda *c: np.array(c, np.float32) / 255

CASE, PLATE, KEY = (30, 30, 32), (12, 12, 13), (48, 78, 88)
WHITE, RED, GREEN = (236, 236, 232), (228, 52, 40), (64, 214, 44)
KRED = (252, 74, 56)
INK = dict(BLUE=(34, 132, 232), RED=RED, MAGENTA=(222, 62, 204), GREEN=GREEN, CYAN=(40, 176, 236),
           YELLOW=(242, 196, 24), WHITE=WHITE)
STRIPES = ((232, 48, 36), (244, 190, 24), (56, 196, 52), (0, 150, 222))
PAL = dict(
    well=(srgb(10, 10, 11), .8, 0), black=(srgb(17, 17, 18), .6, 0), metal=(srgb(196, 196, 190), .32, 1),
    gold=(srgb(214, 190, 120), .3, 1), pcb=(srgb(20, 21, 22), .6, 0), rubber=(srgb(24, 24, 25), .85, 0),
    white=(srgb(214, 210, 196), .45, 0))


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


def sinclair(c, x0, y0, width, col=WHITE):
    """The moulded logo, from its blocks."""
    k = width / 85.5
    for a, b, lo, hi in L.LOGO_RECTS:
        c.rect(x0 + a * k - .02, x0 + b * k + .02, y0 + lo * k - .02, y0 + hi * k + .02, col)


def arrow(c, x, y, d, col=WHITE, s=1.0):
    """Outlined block arrow centred on x, y, pointing d = < > ^ v."""
    pts = [(-2.2, 0), (-.7, 1.15), (-.7, .5), (2.0, .5), (2.0, -.5), (-.7, -.5), (-.7, -1.15)]
    if d in "^v":  # wide and flat
        pts = [(-1.2, 0), (.1, 2.0), (.1, .9), (1.0, .9), (1.0, -.9), (.1, -.9), (.1, -2.0)]
    f = {"<": lambda u, v: (u, v), ">": lambda u, v: (-u, v), "^": lambda u, v: (v, -u), "v": lambda u, v: (v, u)}[d]
    c.line([(x + s * f(u, v)[0], y + s * f(u, v)[1]) for u, v in pts], .32, col, closed=True)


def up_arrow(c, x, y, col):
    c.line([(x, y - 1.1), (x, y + 1.1)], .36, col)
    c.line([(x - .8, y + .3), (x, y + 1.15), (x + .8, y + .3)], .36, col)


def rainbow(u, v):
    """Stripe index at a point of the unfolded top, or -1."""
    x0, k, w = L.RAINBOW
    i = np.floor((u - x0 - k * v) / w).astype(int)
    return np.where((i >= 0) & (i < 4), i, -1)


def plate_decal():
    hw, y0, y1 = L.PLATE[:3]
    c = Canvas(-hw - 1, hw + 1, y0 - 1, y1 + 1, 20, PLATE)
    x0, k, w = L.RAINBOW
    for i, col in enumerate(STRIPES):
        a = x0 + i * w
        c.poly([(a + k * 0, 0), (a + w + .02, 0), (a + w + .02 + k * 110, 110), (a + k * 110, 110)], col, 90)
    for name, row, x, wd in L.KEYS:
        y = L.ROW_Y[row]
        xl = x - wd / 2 + 1.3
        if name in L.NUM:
            cn, wt, _, below, _ = L.NUM[name]
            if cn == "BLACK":
                c.rect(xl - .4, xl + 10.2, y + 10.2, y + 13.4, WHITE)
                c.text(cn, xl + .6, y + 10.85, 1.9, PLATE, name=REG, track=.22, bold=.02)
            elif cn:
                c.text(cn, xl, y + 10.0, 1.95, INK[cn], name=REG, bold=.09, track=.08, maxw=16.5)
            if wt in "<>^v":
                arrow(c, xl + 2.6, y + 7.7, wt)
            else:
                c.text(wt, xl, y + 6.7, 1.95, WHITE, maxw=16.4)
            c.text(below, xl + .3, y - 8.6, 1.9, RED, name=REG, bold=.09, track=.08)
        elif name in L.LET:
            above, _, _, below = L.LET[name]
            c.text(above, xl, y + 6.5, 1.95, GREEN, name=REG, bold=.09, track=.08)
            if len(below) == 1:
                c.text(below, x - 5.2, y - 7.9 + (.6 if below == "~" else 0), 1.5 * (1.6 if below == "~" else 1), RED, "c", REG, bold=.09)
            else:
                c.text(below, xl + .3, y - 8.6, 1.9, RED, name=REG, bold=.09, track=.08)
    return c


def key_decal(name, w):
    c = Canvas(-w / 2, w / 2, -L.KEY_D / 2, L.KEY_D / 2, 24, KEY)
    hw = w / 2 - .45  # the flat top
    if name in L.NUM:
        _, _, sym, _, blk = L.NUM[name]
        c.text(name, -hw + 1.8, -1.7, 3.8, WHITE)
        if name == "0":
            c.line([(-hw + 2.3, -1.9), (-hw + 4.4, 2.3)], .3, WHITE)
        if blk is not None:
            a, b, lo, hi = 1.7, 4.7, 1.3, 3.6
            c.rect(a, b, lo, hi, WHITE)
            mx, my, e = (a + b) / 2, (lo + hi) / 2, .22
            for q, (qa, qb, ql, qh) in zip(blk, ((a + e, mx, my, hi - e), (mx, b - e, my, hi - e), (a + e, mx, lo + e, my), (mx, b - e, lo + e, my))):
                if q == "1":
                    c.rect(qa, qb, ql, qh, KEY, 0)
        if sym == "_":
            c.line([(1.6, -3.3), (4.9, -3.3)], .34, KRED)
        else:
            c.text(sym, 3.2, -3.8 + (1.0 if sym == "'" else 0), 2.2, KRED, "c")
    elif name in L.LET:
        _, sym, word, _ = L.LET[name]
        c.text(name, -hw + 1.3, .1, 3.7, WHITE)
        if name == "H":
            up_arrow(c, 3.3, 1.9, KRED)
        elif sym in ("<=", "<>", ">=", "<", ">"):
            cx = 3.3 - (len(sym) - 1) * 1.05
            for ch in sym:
                if ch == "=":
                    for dy in (-.5, .5):
                        c.line([(cx - .65, 1.75 + dy), (cx + .65, 1.75 + dy)], .4, KRED)
                else:
                    sg = 1 if ch == "<" else -1
                    c.line([(cx + sg * .5, 3.0), (cx - sg * .5, 1.75), (cx + sg * .5, .5)], .42, KRED)
                cx += 2.1
        elif len(sym) > 1 and sym.isalpha():
            c.text(sym, hw - 1.2, 1.3, 1.55, KRED, "r", maxw=6.6)
        else:
            dy = {",": 1.1, ".": 1.1, '"': .2, "*": -.2, "-": .3, "+": .2, "=": .2}.get(sym, 0)
            c.text(sym, 3.9 if sym in "-+=*,." else 3.4, .8 + dy, 3.0 if sym in "-+=*,." else 2.25, KRED, "c")
        c.text(word, hw - 1.4, -3.7, 1.9, WHITE, "r", maxw=10.4)
    elif name == "CAPS_SHIFT":
        c.text("CAPS", 0, .5, 2.25, WHITE, "c", track=.1)
        c.text("SHIFT", 0, -2.9, 2.25, WHITE, "c", track=.1)
    elif name == "SYMBOL_SHIFT":
        c.text("SYMBOL", 0, .4, 1.65, KRED, "c")
        c.text("SHIFT", 0, -2.5, 1.65, KRED, "c")
    elif name == "ENTER":
        c.text("ENTER", 0, -.95, 1.9, WHITE, "c", track=.08)
    elif name == "SPACE":
        c.text("BREAK", 0, 1.0, 1.75, WHITE, "c", track=.08)
        c.text("SPACE", 0, -2.9, 2.75, WHITE, "c", track=.05)
    return c


def top_decal():
    x = L.NAME[0]
    c = Canvas(x - 2, x + 40, L.NAME[1] - 2, L.NAME[1] + 5, 20, CASE)
    for ch, gap in zip("ZX Spectrum", (1.3, 0) + (.5,) * 9):
        x += c.text(ch, x, L.NAME[1], L.NAME[2], WHITE, name=REG, bold=.05) + gap
    return c


def rear_decal():
    """Rear face in (-x, z), as read from behind."""
    c = Canvas(-L.HW, L.HW, L.LABEL_Z - 1, L.LABEL_Z + 4.5, 20)
    for t, x in (("9V DC", L.DC_X + 5.0), ("MIC", L.MIC_X), ("EAR", L.EAR_X), ("TV", L.TV_X)):
        c.text(t, -x, L.LABEL_Z, 3.0, WHITE, "c", REG, track=.55, bold=.03)
    return c


def under_decal():
    """Underside in (-x, y), so it reads right from below."""
    c = Canvas(-L.HW, L.HW, 0, L.DEPTH, 12, CASE)  # colour, and holes in the mask
    e = Canvas(-L.HW, L.HW, 0, L.DEPTH, 12)  # moulded lettering
    x0, x1, y, p, n = L.VENTS
    for i in range(n):
        c.rect(-x1, -x0, y - i * p - 2.1, y - i * p, (6, 6, 6))
    sx, sy, r = L.SPEAKER
    for i in range(12):
        a = np.radians(30 * i + 15)
        hx, hy = sx + r * np.cos(a), sy + r * np.sin(a)
        if not any(f[0] - 2 < hx < f[1] + 2 and f[2] - 2 < hy < f[3] + 2 for f in L.FEET):
            c.disc(-hx, hy, 1.3, (6, 6, 6))
    for x, y in L.SCREWS:
        c.disc(-x, y, 2.6, (9, 9, 9))
        c.disc(-x, y, 1.9, (70, 70, 66), 160)
        for dx, dy in ((1.3, 0), (0, 1.3)):
            c.line([(-x - dx, y - dy), (-x + dx, y + dy)], .5, (20, 20, 20), 160)
    c.disc(1, 80, 1.0, (12, 12, 12))
    a, b, lo, hi = L.PANEL
    e.line([(-b, lo), (-a, lo), (-a, hi), (-b, hi)], .35, m=140, closed=True)
    sinclair(e, 1 - 21, 28.3, 42)
    e.text("ZX SPECTRUM", 1, 22.8, 3.9, align="c", name=REG, bold=.03, maxw=42)
    e.text("PERSONAL COMPUTER", 1, 18.4, 2.4, align="c", name=REG, maxw=42)
    e.text("USE ONLY APPROVED AC ADAPTOR", 1, 15.0, 1.5, align="c", name=REG, bold=.02, maxw=42)
    e.text("PATENT PENDING", 1, 11.0, 1.7, align="c", name=REG, bold=.02, track=.3)
    # the yellow sticker
    s = (6.9, 30.2, 122.7, 139.2)
    r = 2.0
    c.rect(s[0] + r, s[1] - r, s[2], s[3], (246, 200, 30), 40)
    c.rect(s[0], s[1], s[2] + r, s[3] - r, (246, 200, 30), 40)
    for qx in (s[0] + r, s[1] - r):
        for qy in (s[2] + r, s[3] - r):
            c.disc(qx, qy, r, (246, 200, 30), 40)
    c.text("48K", (s[0] + s[1]) / 2, s[2] + 4.6, 7.2, (38, 34, 30), "c", m=40)
    return c, e


def serial_decal():
    x0, x1 = L.EDGE
    c = Canvas(-x1, -x0, 129, 144, 16, (22, 22, 24))
    c.text("001-048482", -(x0 + x1) / 2, 134.3, 4.6, (214, 60, 44), "c", REG, track=.5)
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
    is_ = lambda n: mat == mats.index(n)
    for n, (c, r, m) in PAL.items():
        k = is_(n)
        col[k], rough[k], metal[k] = c, r, m
    mix = lambda a, b, v: a * (1 - v[:, None]) + b * v[:, None]
    # the shell and faceplate are painted in the plate's frame
    cs, sn = math.cos(L.TILT), math.sin(L.TILT)
    tilted = is_("case") | is_("plate") | is_("well")
    world, wnrm = pos.copy(), nrm.copy()
    y, z = world[:, 1], world[:, 2] - L.FRONT_Z
    pos[tilted, 1], pos[tilted, 2] = (y * cs + z * sn)[tilted], (z * cs - y * sn + L.CASE_Z)[tilted]
    nrm[tilted, 1], nrm[tilted, 2] = (wnrm[:, 1] * cs + wnrm[:, 2] * sn)[tilted], (wnrm[:, 2] * cs - wnrm[:, 1] * sn)[tilted]

    # ---- case
    k = np.where(is_("case"))[0]
    p, n = pos[k], nrm[k]
    x, y, z = p[:, 0], p[:, 1], p[:, 2]
    c = np.broadcast_to(srgb(*CASE), (len(k), 3)).copy()
    grain = .6 * noise(p, .5, 1) + .4 * noise(p, .24, 2)
    blot = noise(p, 30, 3) + .5 * noise(p, 11, 4)
    up = n[:, 2] > .9
    # the lip round the faceplate is smooth and shiny, the raised part coarse, the base fine
    lip = step(L.RISER[0] - 9, L.RISER[0] - 13, y) * (z < L.PLATE_Z + 1)
    raised = (n[:, 2] > -.2) * (1 - lip)
    logo = up & (z > L.TOP_Z + L.LOGO_H - .1)
    amp = (.008 + .026 * raised) * (1 - lip) * ~logo + .0005
    hh = grain * amp
    c *= (1 + .02 * blot + 1.5 * grain * amp)[:, None]
    r = .5 + .04 * blot + (.04 + .06 * raised) * grain
    r = r * (1 - lip) + .27 * lip
    r[logo] = .33
    c[logo] *= .9

    # the printed name
    td = top_decal()
    top = up & (z > L.TOP_Z - .2) & ~logo
    nm_ = sample(td.mask(), td, x, y) * top
    c = mix(c, sample(td.rgb(), td, x, y), nm_ * (nm_ > .02))
    hh = hh * (1 - nm_)
    r = r * (1 - nm_) + .4 * nm_

    # rear labels, moulded and filled with red
    rd = rear_decal()
    m = sample(rd.mask(.03), rd, -world[k, 0], world[k, 2]) * (wnrm[k, 1] > .7)
    c = mix(c, np.broadcast_to(srgb(132, 36, 30), c.shape), m)
    hh -= .12 * m
    col[k], rough[k], h[k] = c, r, hh

    # ---- base
    k = np.where(is_("base"))[0]
    p, n = pos[k], nrm[k]
    x, y, z = p[:, 0], p[:, 1], p[:, 2]
    grain = .6 * noise(p, .5, 1) + .4 * noise(p, .24, 2)
    blot = noise(p, 30, 3) + .5 * noise(p, 11, 4)
    c = srgb(*CASE) * (1 + .02 * blot + .012 * grain)[:, None]
    hh = .008 * grain
    r = .5 + .04 * blot + .04 * grain
    ud, ue = under_decal()
    un = (n[:, 2] < -.7) & (z < 2.9)
    q = np.where(un)[0]
    um = sample(ud.mask(), ud, -x[q], y[q])
    c[q] = sample(ud.rgb(), ud, -x[q], y[q]) * (1 + .02 * blot[q] + .03 * grain[q])[:, None]
    hole = um > .9
    hh[q] -= .7 * (um > .5)
    stick = (um > .1) & (um < .25)
    r[q] = np.where(stick, .38, np.where((um > .5) & ~hole, .35, np.where(hole, 1., r[q])))
    hh[q] = np.where(stick, .06, hh[q])
    em = sample(ue.mask(.06), ue, -x[q], y[q])
    hh[q] += .28 * em
    c[q] *= (1 + .12 * em)[:, None]
    r[q] -= .1 * em
    col[k], rough[k], h[k] = c, r, hh

    # ---- faceplate
    k = np.where(is_("plate"))[0]
    p, n = pos[k], nrm[k]
    pd = plate_decal()
    tp = n[:, 2] > .5
    ink = sample(pd.mask(), pd, p[:, 0], p[:, 1]) * tp
    c = sample(pd.rgb(), pd, p[:, 0], p[:, 1])
    # its cut edge, and under that the gap to the case
    wall = ~tp
    c[wall] = np.where((p[wall, 2] > L.PLATE_Z - 1.0)[:, None], srgb(46, 46, 48), srgb(3, 3, 3))
    col[k] = c
    rough[k] = np.where(tp, .2 + .12 * ink, np.where(p[:, 2] > L.PLATE_Z - 1.0, .35, 1.))
    h[k] = .012 * ink + .0004 * noise(p, .15, 12) * tp
    aoe[k] = np.where(tp, .12, .6)

    # ---- wells: the plate's own edge shows at the top
    k = np.where(is_("well"))[0]
    v = step(L.PLATE_Z - .9, L.PLATE_Z - .5, pos[k][:, 2])
    col[k] = mix(col[k], np.broadcast_to(srgb(52, 52, 54), (len(k), 3)), v)

    # ---- circuit board, and the label in the recess under it
    k = np.where(is_("pcb"))[0]
    p, n = pos[k], nrm[k]
    sdc = serial_decal()
    dn = (n[:, 2] < -.5) & (p[:, 2] < 4)
    col[k[dn]] = sample(sdc.rgb(), sdc, -p[dn, 0], p[dn, 1])
    brd = p[:, 2] > L.SOCKET_Z - 3
    col[k[brd]] = srgb(22, 30, 22)
    f = brd & (np.abs((p[:, 0] / 2.54) % 1 - .5) < .3) & (p[:, 1] > L.BOARD_Y - 6) & (np.abs(n[:, 2]) > .5)
    col[k[f]], rough[k[f]] = srgb(112, 94, 50), .45
    wl = ~dn & ~brd
    col[k[wl]] = srgb(14, 14, 15)
    aoe[k] = .7

    # ---- sockets
    k = np.where(is_("metal"))[0]
    p = pos[k]
    cx = np.where(p[:, 0] < -80, L.TV_X, np.where(p[:, 0] < -42, L.EAR_X, L.MIC_X))
    rr = np.hypot(p[:, 0] - cx, p[:, 2] - L.SOCKET_Z)
    end = nrm[k][:, 1] > .8
    bore = end & (rr < 1.8)
    col[k[bore]] = srgb(8, 8, 8)
    h[k] -= .6 * bore
    ring = end & (np.abs(rr - 2.4) < .15) & (p[:, 0] > -80)
    col[k[ring]] *= .5
    col[k] *= .62
    aoe[is_("metal") | is_("black") | is_("white") | is_("gold")] = .8
    k = np.where(is_("white"))[0]
    rr = np.hypot(pos[k][:, 0] - L.TV_X, pos[k][:, 2] - L.SOCKET_Z - .2)
    col[k[rr < 1.7]] = srgb(8, 8, 8)
    k = np.where(is_("black") & (nrm[:, 1] > .8) & (pos[:, 0] > 80))[0]
    rr = np.hypot(pos[k][:, 0] - L.DC_X, pos[k][:, 2] - L.SOCKET_Z)
    g = (np.abs(rr - 2.6) < .35)
    col[k[g]] = srgb(4, 4, 4)
    h[k] -= .5 * g

    # ---- feet
    k = np.where(is_("rubber"))[0]
    gn = noise(pos[k], .35, 21)
    col[k] *= (1 + .12 * gn)[:, None]
    h[k] = .02 * gn

    # ---- keys
    for name, row, kx, wd in L.KEYS:
        k = np.where(obj == names.index("Key_" + name))[0]
        p, n = pos[k], nrm[k]
        tp = step(.5, .8, n[:, 2]) * (p[:, 2] > L.KEY_H - .3)
        gn = noise(p, .22, 7) * .6 + noise(p, .09, 8) * .4
        c = srgb(*KEY) * (1 + .05 * gn + .03 * noise(p, 5, 9))[:, None]
        r = .74 + .05 * gn
        hh = .01 * gn
        d2 = (p[:, 0] / (wd * .4)) ** 2 + (p[:, 1] / 4) ** 2
        r -= .08 * tp * np.exp(-1.5 * d2)
        kd = key_decal(name, wd)
        v = sample(kd.mask(), kd, p[:, 0], p[:, 1]) * tp
        c = mix(c, sample(kd.rgb(), kd, p[:, 0], p[:, 1]) * (1 + .03 * gn)[:, None], (v > .01) * tp)
        hh += .012 * v
        c *= (.4 + .6 * step(-2.8, .6, p[:, 2]))[:, None]
        col[k], rough[k], h[k] = c, r, hh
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
    sv(C, "spectrum_basecolor.png")
    sv(orm, "spectrum_orm.png")
    sv(nm * .5 + .5, "spectrum_normal.png")


main()
