"""Paint the 1084 atlas from the triangles and occlusion build_1084.py dumped.
  python3 make_textures.py <workdir>"""

import os
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

import layout as L

HERE = os.path.dirname(os.path.abspath(__file__))
WORK = sys.argv[1]
FONTS = "/usr/share/fonts/"
SANS, SANS_BOLD, BADGE_FONT, LOGO_FONT = (FONTS + f for f in (
    "liberation/LiberationSans-Regular.ttf", "liberation/LiberationSans-Bold.ttf", "liberation/LiberationSans-BoldItalic.ttf", "noto/NotoSans-Bold.ttf"))
SIZE = 4096
srgb = lambda *c: np.array(c, np.float32) / 255

CASE, FRAME, DARK = srgb(203, 199, 185), srgb(151, 147, 135), srgb(17, 16, 15)
BLUE, RED = srgb(20, 58, 138), srgb(196, 50, 44)
PAL = dict(
    groove=(srgb(150, 144, 129), .7, 0), rim=(srgb(13, 13, 13), .45, 0), black=(srgb(17, 17, 18), .45, 0), metal=(srgb(176, 176, 172), .35, .7),
    red=(srgb(168, 26, 34), .4, 0), yellow=(srgb(216, 196, 30), .4, 0), white=(srgb(224, 224, 220), .4, 0), knob=(srgb(104, 105, 106), .6, 0),
    led=(srgb(120, 14, 12), .15, 0), foot=(CASE * .97, .6, 0), dark=(DARK, .9, 0))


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


def cbm_logo(c, flags, x, y, h, red=None):
    """The C= mark, h mm high, from x on; its lower flag in another mask."""
    r = h / 2
    cx = x + r
    c.disc(cx, y, r)
    c.disc(cx, y, r * .5, 0)
    c.poly([(cx + r * .3, y + r * 1.1), (cx + r * 1.1, y + r * 1.1), (cx + r * 1.1, y - r * 1.1), (cx + r * .3, y - r * 1.1)], 0)
    g, a, b, t = r * .07, cx + r * .42, cx + r * 1.32, r * .45
    c.poly([(a, y + g), (a, y + t), (b, y + t), (b - t * .95, y + g)])
    (red or c).poly([(a, y - g), (a, y - t), (b, y - t), (b - t * .95, y - g)])


def strip_decals():
    """Blue, red, black and pale masks over the strip in (x, z)."""
    b = (-176, 176, 18, 50)
    blue, red, black, pale, bars = (Canvas(*b) for _ in range(5))
    x0, x1, z0, z1 = L.BADGE
    pale.rrect(x0, x1, z0, z1, .3)
    black.rrect(x0, x1, z0, z1, .3, .32)
    bars.text("1084", (x0 + x1) / 2 + .3, (z0 + z1) / 2, 7.4, BADGE_FONT, 24.5, .12)
    x0, x1, z = L.LOGO
    cbm_logo(blue, None, x0, z, 8.2, red)
    blue.text("Commodore", x0 + 10.9, z, 5.9, LOGO_FONT, x1 - x0 - 10.9, .03, anchor="l")
    x = L.LED[0]
    black.text("POWER", x, L.POWER_Z, 2.25, SANS_BOLD, 11.4)
    black.ring(x, L.POWER_SIGN_Z, 1.75, .28)
    black.line([(x, L.POWER_SIGN_Z - .95), (x, L.POWER_SIGN_Z + .95)], .3)
    return blue, red, black, pale, bars


def panel_decal():
    """What is raised on the connector panel, in (-x, z): it is read from behind."""
    c = Canvas(-140, 140, 8, 60, 24)
    t = lambda s, x, z, h=2.3, **k: c.text(s, -x, z, h, **k)
    t("CVBS", 114.2, 36.6)
    t("LCA", 114.6, 31.8)
    for z, up in ((36.6, 1), (31.8, 0)):
        x = -121.2
        c.line([(x - 1.7, z - 1), (x - .9, z - 1), (x - .9, z + (.2 if up else 1)), (x + .9, z + (.2 if up else 1)), (x + .9, z - 1), (x + 1.7, z - 1)], .3)
    t("C", 74.4, 50.7)
    t("A", 67.6, 37.9)
    for s, x, z in (("CVBS / L", 91, 27.8), ("AUDIO", 76, 27.8), ("TTL RGB", 53.7, 26.6), ("lin. RGB", 33.3, 26.6), ("VCR", -53.1, 42.4), ("V. HEIGHT", -71.5, 30.8),
                    ("VERT.", -89.4, 30.4), ("CENTERING", -98.5, 33.9), ("HORIZ.", -107.4, 30.4), ("H. WIDTH", -125, 30.2)):
        t(s, x, z)
    for i, x in enumerate((-71.6, -89.2, -107.4, -125)):
        x, z = -x, 50.4
        c.rrect(x - 3.2, x + 3.2, z - 2.4, z + 2.4, .8, .3)
        if i == 0:
            c.line([(x, z - 1.6), (x, z + 1.6)], .3)
            for s in (1, -1):
                c.line([(x - .7, z + s * .9), (x, z + s * 1.6), (x + .7, z + s * .9)], .3)
        elif i == 1:
            c.rrect(x - 2.2, x + 2.2, z - .4, z + 3.6, .6, .3)
        elif i == 2:
            c.rrect(x - .6, x + 4.6, z - 1.5, z + 1.5, .6, .3)
        else:
            c.line([(x - 2.2, z), (x + 2.2, z)], .3)
            for s in (1, -1):
                c.line([(x + s * 1.5, z + .7), (x + s * 2.2, z), (x + s * 1.5, z - .7)], .3)
    return c


def labels():
    """Stickers on the back, in (-x, z): x0, x1, z0, z1, paper, ink, height y."""
    out = []

    def label(x0, x1, z0, z1, paper):
        p, i = Canvas(x0, x1, z0, z1, 48), Canvas(x0, x1, z0, z1, 48)
        p.rrect(x0 + .1, x1 - .1, z0 + .1, z1 - .1, .8)
        out.append((x0, x1, z0, z1, paper, p, i))
        return i

    c = label(*L.LABELS[0], srgb(228, 224, 208))
    for s, x, z, w in (("TYPE", -12.5, 129.5, 7.6), ("1084-P", 2.6, 129.5, 11.5), ("VDE", 17.8, 129.5, 6.6), ("220V", -12.5, 125.4, 7.6), ("50Hz", 4.2, 125.4, 8), ("75W", 17.8, 125.4, 7)):
        c.text(s, x, z, 2.1, SANS_BOLD, w)
    c.line([(-6.6 + i * .5, 125.4 + .7 * np.sin(i * np.pi / 5)) for i in range(11)], .3)
    cbm_logo(c, None, -14, 118.4, 3.4)
    c.text("commodore", -9.6, 118.3, 2.5, SANS_BOLD, 20, anchor="l")
    c.rrect(15, 20, 113.4, 118.4, 0, .35)
    c.rrect(16.3, 18.7, 114.7, 117.1, 0, .35)
    c.text("Made in Taiwan", -14.6, 110.6, 2.0, SANS_BOLD, 23, anchor="l")
    c.text("NR. 11 09108674 2", 2, 106.2, 1.4, SANS, 24)

    c = label(*L.LABELS[1], srgb(214, 200, 164))
    for s, z, h, f, w in (("Allgemeine Genehmigung VFG 1046/1984", 182, 1.35, SANS_BOLD, 46), ("Nds 603/88 Rö.", 179.4, 1.35, SANS_BOLD, 17),
                          ("Die in diesem Gerät entstehende Röntgenstrahlung ist", 177, 1.2, SANS, 55), ("ausreichend abgeschirmt (Ortsdosisleistung in 0,1 m", 175, 1.2, SANS, 54),
                          ("Abstand weniger als 1,0 µSv/h.)", 173, 1.2, SANS, 33), ("Beschleunigungsspannung maximal 25 kV.", 171.2, 1.2, SANS, 44)):
        c.text(s, -1, z, h, f, w)

    c = label(*L.LABELS[2], srgb(226, 226, 220))
    c.text("WARNING", -127.5, 83.7, 1.5, SANS_BOLD, 10)
    for i, s in enumerate(("ALWAYS remove mains plug from wall socket", "before any Service operation. NEVER remove", "covers unless qualified to do so, this unit", "contains dangerous voltages.")):
        c.text(s, -150.6, 80.6 - i * 2.6, 1.25, SANS, 46 if i < 3 else 30, anchor="l")
    c.text("3113 306 04581", -105, 70.4, 1.2, SANS, 14, anchor="r")
    return out


def din_decal(n):
    c = Canvas(-8, 8, -8, 8)
    for i in range(n - 1):
        a = np.radians(-45 + 270 / (n - 2) * i)
        c.line([(r * np.cos(a), r * np.sin(a)) for r in (2.9, 5.2)], 1.0)
    c.disc(0, 0, .9)
    c.poly([(-1.4, -5.6), (1.4, -5.6), (1.4, -7.4), (-1.4, -7.4)])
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

def row(u, count, thin):
    """A row of slots around 0: how much of one is at u."""
    half = (count - 1) / 2
    k = np.clip(np.round(u / L.PITCH + half), 0, count - 1) - half
    return line(u - k * L.PITCH, L.VENT - thin, .16)


def within(x, a, b, soft=.15):
    return step(a - soft, a + soft, x) * (1 - step(b - soft, b + soft, x))


def vents(p, n, thin=0.0):
    """How open each point of the case is, and how deep a slot goes there: 1
    is a hole, and what is less has a floor of plastic."""
    x, y, z = p.T
    ax = np.abs(x)
    slot, deep = np.zeros(len(p), np.float32), np.ones(len(p), np.float32)
    flange = (y > 340) & (ax < L.BOX[0] + 2.2) & (z > L.BOX[1] - 2) & (z < L.BOX[2] + 2.2) & (n[:, 1] > -2)

    def put(where, s, d=1.0):
        k = where & (s > slot)
        slot[k] = s[k]
        deep[k] = np.broadcast_to(d, len(p))[k]

    back = (y > 340) & (y < 352) & (n[:, 1] > .8) & ~flange
    slope = (n[:, 2] > .3) & (n[:, 1] > .1) & (y > 172) & (y < 352) & ~flange
    # Along the top of the back wall, over its edge
    bars = np.maximum(within(z, 229.4, 231.3), within(z, 235.2, 236.8))
    put(back & (z > 215), row(x, 55, thin) * within(z, 225.4, 300), 1 - .75 * bars)
    put(slope & (y > 325), row(x, 55, thin) * step(334.8, 335.1, y), .42 - .15 * within((y - 335) % 4.2, 2.9, 4.2))
    # Under the handle, on both sides of its fold
    hump = (n[:, 1] > .8) & (y < 176) & (y > 168)
    put(hump, row(x, 46, thin) * within(z, 290, 306.4), .75 - .3 * within(z, 299, 300.8))
    put(slope & (y < 200), row(x, 57, thin) * (y < 196), .42 - .15 * within((y - 172) % 5, 3.4, 5))
    # The neck
    by = y > 351.5
    face, bw = by & (y > 396), np.abs(p[:, 0])
    top, low, side = by & (n[:, 2] > .3), by & (n[:, 2] < -.3), by & (np.abs(n[:, 0]) > .5)
    put((face | by & (y > 394)) & (z > 180) & ~side, row(x, 25, thin) * step(188.0, 188.3, z), 1 - .6 * within(z, 191.6, 193.2))
    put(top, row(x, 25, thin) * step(371.8, 372.1, y), .45 - .15 * within((y - 372) % 4.2, 2.9, 4.2))
    put((face | by & (y > 394)) & (z < 100) & ~side, row(x, 25, thin) * (1 - step(84.4, 84.7, z)))
    put(low, row(x, 25, thin) * step(370.8, 371.1, y), step(378, 379, y) * .55 + .45)
    r16 = row(z - 132.3, 16, thin)
    put((face | by & (y > 394)) & (bw > 60), r16 * step(69.6, 69.9, bw))
    put(side, r16 * step(354.2, 354.5, y), .4 + .6 * step(362, 388, y))
    # The sides: grooves, open where the speaker is and at both ends
    wall = (np.abs(n[:, 0]) > .7) & (y < 352) & (y > 220) & (ax > 150)
    rows = np.array(L.SIDE_ROWS)
    i = np.clip(np.round((z - rows[0]) / 4.9), 0, 16).astype(int)
    g = line(z - rows[i], 2.0 - thin, .16)
    curve = 260 + 34.5 - (39 - np.sqrt(np.maximum(39 ** 2 - (rows[i] - 124) ** 2, 0)))
    holes = np.maximum(np.maximum(within(y, 228.2, 252), within(y, 260, curve)), step(326, 326.3, y)) * ((i >= 2) & (i <= 13))
    put(wall, g * step(228, 228.3, y), .16 + .84 * holes)
    put(back & (ax > 150), g * step(154.4, 154.7, ax), np.where((i >= 2) & (i <= 13), 1.0, .16))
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
    aoe[is_("groove") | is_("foot")] = .05
    for n, (c, r, m) in PAL.items():
        k = is_(n)
        col[k], rough[k], metal[k] = c, r, m

    # ---- plastics: the back's grain is coarser than the front's
    k = np.where(is_("case") | is_("label") | is_("strip") | is_("panel") | is_("frame") | is_("foot"))[0]
    p, n, m = pos[k], nrm[k], mat[k]
    fr, st = m == mats.index("frame"), m == mats.index("strip")
    c = np.where(fr[:, None], FRAME, CASE).astype(np.float32)
    c[m == mats.index("panel")] *= .97
    blot = noise(p, 45, 3) + .5 * noise(p, 14, 4)
    fine = .6 * noise(p, .5, 1) + .4 * noise(p, .27, 2)
    coarse = .7 * noise(p, 1.5, 5) + .4 * noise(p, .7, 6)
    rear = step(63, 67, p[:, 1]) * ~fr * ~st
    c *= (1 + .012 * blot + .014 * fine * (1 - .5 * st) + .012 * coarse * rear)[:, None]
    hh = fine * .012 * (1 - rear) * (1 - .55 * st) + coarse * .034 * rear
    r = .52 + .03 * blot + .05 * fine + .05 * fr - .05 * st

    # The seam between the front and the back
    case = m == mats.index("case")
    sm = line(p[:, 1] - L.SEAM_Y, .55) * case
    hh -= .4 * sm
    c = mix(c, srgb(62, 58, 50), .8 * sm)

    # ---- vents
    slot, deep = vents(p, n)
    slot, core = slot * case, vents(p, n, .7)[0]
    deep_ = deep * (.55 + .45 * core)
    floor = mix(np.broadcast_to(CASE * .66, c.shape), DARK, np.clip((deep_ - .3) / .5, 0, 1))
    floor = np.where((deep < .2)[:, None], CASE * .86, floor)
    c = c * (1 - slot[:, None]) + floor * slot[:, None]
    hh -= slot * np.clip(.25 + .75 * deep, 0, 1) * .75
    r = r * (1 - slot) + .8 * slot

    # ---- the neck's label field
    face = case & (p[:, 1] > 396) & (n[:, 1] > .8)
    x, z = np.abs(p[:, 0]), p[:, 2]
    dx, dz = x - (68.2 - 3), np.abs(z - 136.25) - (48.25 - 3)
    sd = np.hypot(np.maximum(dx, 0), np.maximum(dz, 0)) + np.minimum(np.maximum(dx, dz), 0) - 3
    ln = line(sd, .5) * face
    hh -= .22 * ln + .1 * (sd < 0) * face
    c = mix(c, CASE * .72, .75 * ln)
    # The notches of its lid
    nt = case & (p[:, 1] > 345) & (p[:, 1] < 372) & (n[:, 2] < -.5) & (z > 60)
    v = nt * within(x, 65, 76) * within(p[:, 1], 351.4, 359.5)
    c = mix(c, DARK, v)

    # ---- the headphone jack
    y0, z0 = L.JACK
    d = np.hypot(p[:, 1] - y0, z - z0)
    j = case & (n[:, 0] < -.7)
    c = mix(c, CASE * .9, j * (1 - step(4.3, 4.5, d)))
    hh = np.where(j & (d < 4.4), -.15, hh)
    c = mix(c, srgb(170, 170, 166), j * (1 - step(3.1, 3.3, d)))
    c = mix(c, DARK, j * (1 - step(2.0, 2.2, d)))
    r = np.where(j & (d < 3.2), .3, r)
    metal[k[j & (d < 3.2) & (d > 2.1)]] = .8

    # ---- stickers
    back = (m == mats.index("label"))
    for x0, x1, z0, z1, paper, sheet, ink in labels():
        q = back & (-p[:, 0] > x0 - 1) & (-p[:, 0] < x1 + 1) & (z > z0 - 1) & (z < z1 + 1)
        a, b = sheet.at(-p[q, 0], z[q]), ink.at(-p[q, 0], z[q])
        worn = 1 - .25 * step(.35, .9, noise(p[q], 2.2, 11))
        c[q] = mix(mix(c[q], paper * (1 + .02 * blot[q])[:, None], a), srgb(38, 36, 40), b * worn)
        r[q] = r[q] * (1 - a) + .42 * a
        hh[q] = hh[q] * (1 - .8 * a) + .1 * a

    # ---- underneath: vents and a grid of holes
    u = case & (n[:, 2] < -.7) & (p[:, 1] > 95) & (p[:, 1] < 235)
    v = u * line((p[:, 0] + 500) % 10 - 5, 3.2) * line((p[:, 1] - 95) % 17.5 - 8.75, 13) * (np.abs(p[:, 0]) < 120)
    c = mix(c, DARK, v)
    hh -= .6 * v

    # ---- the strip's print
    q = np.where(st & (n[:, 1] < -.6))[0]
    blue, red, black, pale, bars = strip_decals()
    X, Z = p[q, 0], z[q]
    a = pale.at(X, Z)
    c[q] = mix(c[q], srgb(214, 211, 190), a)
    r[q] = r[q] * (1 - a) + .3 * a
    hh[q] *= 1 - .8 * a
    z0, z1 = L.BADGE[2:]
    f = ((Z - z0) / (z1 - z0) * 11.5) % 1
    lines = step(.0, .12, f) * (1 - step(.52, .64, f))
    ink = srgb(150, 168, 190) * (1 - lines[:, None]) + srgb(66, 104, 160) * lines[:, None]
    c[q] = mix(c[q], ink, bars.at(X, Z))
    for d, i in ((blue, BLUE), (red, RED), (black, srgb(44, 42, 40))):
        v = d.at(X, Z)
        c[q] = mix(c[q], i, v)
        hh[q] = hh[q] * (1 - .6 * v) + (.03 * v if d is not black else 0)
    # Rubbed edges
    e = st & (n[:, 1] > -.9)
    r = np.where(e, r - .05, r)

    # ---- the connector panel
    pn = m == mats.index("panel")
    q = np.where(pn & (n[:, 1] > .8) & (np.abs(p[:, 1] - L.RECESS[4]) < 1.0))[0]
    relief = panel_decal()
    X, Z = p[q, 0], z[q]
    v = relief.at(-X, Z, .06)
    hh[q] += .42 * v
    edge = np.clip(relief.at(-X, Z, .28) - relief.at(-X, Z), 0, 1)
    c[q] *= (1 - .8 * edge + .06 * v)[:, None]
    hw, z0, z1 = L.PANEL_LINE
    dx, dz = np.abs(X) - (hw - 2), np.abs(Z - (z0 + z1) / 2) - ((z1 - z0) / 2 - 2)
    sd = np.hypot(np.maximum(dx, 0), np.maximum(dz, 0)) + np.minimum(np.maximum(dx, dz), 0) - 2
    ln = line(sd, .45)
    hh[q] -= .22 * ln
    c[q] = mix(c[q], CASE * .74, .6 * ln)
    # The SCART socket that is not there: its lid, still held by its bridges
    sx, sz, sw, sh = L.SCART
    q = np.where(pn & (n[:, 1] > .8) & (np.abs(p[:, 1] - L.RECESS[4] + 1.6) < .4) & (np.abs(p[:, 0] - sx) < sw / 2 + 1))[0]
    X, Z = p[q, 0] - sx, z[q] - sz
    dx, dz = np.abs(X) - (23.6 - 3), np.abs(Z) - (8.2 - 3)
    sd = np.hypot(np.maximum(dx, 0), np.maximum(dz, 0)) + np.minimum(np.maximum(dx, dz), 0) - 3
    v = line(sd, .8) * (1 - np.maximum(line(np.abs(X) - 9.5, 2.0) * (np.abs(Z) > 6), line(Z, 2.0) * (np.abs(X) > 20)))
    c[q] = mix(c[q], DARK, v)
    hh[q] -= .5 * v
    col[k], rough[k], h[k] = c, r, hh

    # ---- sockets
    for (x0, z0, pins) in L.DIN:
        k = np.where(is_("black") & (np.hypot(pos[:, 0] - x0, pos[:, 2] - z0) < 7.2) & (pos[:, 1] > L.RECESS[4]) & (nrm[:, 1] > .8))[0]
        v = din_decal(pins).at(-(pos[k, 0] - x0), pos[k, 2] - z0)
        col[k] = mix(np.broadcast_to(srgb(25, 25, 27), (len(k), 3)), srgb(3, 3, 3), v)
        h[k] = -.5 * v
    for (x0, z0, c) in L.RCA:
        k = np.where(is_(c))[0]
        d = np.hypot(pos[k, 0] - x0, pos[k, 2] - z0)
        o = d < 4
        col[k[o]] = mix(col[k[o]], srgb(150, 150, 146), 1 - step(1.9, 2.0, d[o]))
        col[k[o]] = mix(col[k[o]], DARK, 1 - step(1.6, 1.7, d[o]))
    # Slots of the knobs and the cross of the screw
    for i, (x0, z0) in enumerate(L.KNOBS):
        k = np.where(is_("knob") & (np.hypot(pos[:, 0] - x0, pos[:, 2] - z0) < 4.6))[0]
        p = pos[k] - (x0, 0, z0)
        a = np.radians((95, 60, 20)[i])
        v = line(p[:, 0] * np.sin(a) - p[:, 2] * np.cos(a), .9) * (nrm[k, 1] > .8)
        rib = np.cos(np.arctan2(p[:, 2], p[:, 0]) * 24) * (np.abs(nrm[k, 1]) < .5)
        col[k] *= (1 - .75 * v + .1 * rib)[:, None]
        h[k] = -.5 * v + .12 * rib
    x0, z0 = L.SCREW
    k = np.where(is_("metal") & (np.hypot(pos[:, 0] - x0, pos[:, 2] - z0) < 3.2))[0]
    dx, dz = pos[k, 0] - x0, pos[k, 2] - z0
    v = np.maximum(line(dx + dz, .9) * (np.abs(dx - dz) < 2.6), line(dx - dz, .9) * (np.abs(dx + dz) < 2.6)) * (nrm[k, 1] > .8)
    col[k] *= (1 - .75 * v)[:, None]
    h[k] = -.4 * v
    # Clips in the groove around the frame
    k = np.where(is_("groove"))[0]
    p = pos[k]
    v = np.maximum(within(np.abs(p[:, 0]), 104, 119) * (p[:, 2] > 298), within(p[:, 2], 88, 103) * (np.abs(p[:, 0]) > 160))
    col[k] = mix(col[k], DARK, v)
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
        Image.fromarray((np.clip(a, 0, 1) * 255 + .5).astype(np.uint8)).save(os.path.join(HERE, "textures", f"1084_{n}.png"))


main()
