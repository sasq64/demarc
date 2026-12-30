"""Paint the C64 atlas from the triangles and occlusion build_c64.py dumped.
  python3 make_textures.py <workdir>"""

import os
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

import layout as L

HERE = os.path.dirname(os.path.abspath(__file__))
WORK = sys.argv[1]
FONT = os.path.join(HERE, "../../demarc-logo/C64Keyboard-Regular.otf")
SIZE = 4096
D = 32  # decal pixels per mm
rng = np.random.default_rng(64)
srgb = lambda *c: np.array(c, np.float32) / 255

CASE, DARK, GREY = srgb(198, 191, 172), srgb(43, 36, 28), srgb(112, 105, 91)
LEGEND, LEGEND_F = srgb(232, 227, 212), srgb(226, 221, 206)
PAL = dict(
    well=(srgb(16, 14, 12), .8, 0), panel=(srgb(40, 42, 45), .5, 0), black=(srgb(18, 18, 19), .62, 0),
    metal=(srgb(190, 190, 186), .38, .6), gold=(srgb(214, 200, 160), .3, 1), pcb=(srgb(188, 186, 156), .5, 0),
    led=(srgb(120, 8, 10), .12, 0), rubber=(srgb(30, 30, 31), .75, 0), brown=(srgb(88, 58, 46), .5, 0))


# ---------------------------------------------------------------- decals

def font(mm):
    """Size giving capitals mm high."""
    f = ImageFont.truetype(FONT, 1000)
    b = f.getbbox("H")
    return ImageFont.truetype(FONT, 1000 * mm * D / (b[3] - b[1]))


class Canvas:
    """Greyscale mask addressed in mm, y up."""

    def __init__(s, x0, x1, y0, y1):
        s.b = (x0, x1, y0, y1)
        s.im = Image.new("L", (int((x1 - x0) * D), int((y1 - y0) * D)), 0)
        s.d = ImageDraw.Draw(s.im)

    def p(s, x, y):
        return ((x - s.b[0]) * D, (s.b[3] - y) * D)

    def text(s, t, x, y, cap, space=0.0, xscale=1.0, fill=255, bold=.045):
        f = font(cap)
        adv = [f.getlength(c) + space * D for c in t]
        w = sum(adv) - space * D
        asc = f.getbbox("H")
        h = asc[3] - asc[1]
        tmp = Image.new("L", (int(w + 2 * h), int(3 * h)), 0)
        d = ImageDraw.Draw(tmp)
        cx = h
        for c, a in zip(t, adv):
            d.text((cx, h - asc[1]), c, font=f, fill=fill, stroke_width=bold * D)
            cx += a
        if xscale != 1:
            tmp = tmp.resize((int(tmp.width * xscale), tmp.height), Image.LANCZOS)
        px, py = s.p(x, y)
        s.im.paste(fill, (int(px - tmp.width / 2), int(py - tmp.height / 2)), tmp.point(lambda v: min(255, v * 255 // max(fill, 1))))

    def glyph(s, t, x, y, cap, bold=.045):
        """One glyph centred on its own ink."""
        f = font(cap)
        b = f.getbbox(t)
        px, py = s.p(x, y)
        s.d.text((px - (b[0] + b[2]) / 2, py - (b[1] + b[3]) / 2), t, font=f, fill=255, stroke_width=bold * D)

    def poly(s, pts, fill=255):
        s.d.polygon([s.p(*q) for q in pts], fill=fill)

    def line(s, pts, w, fill=255):
        q = [s.p(*a) for a in pts]
        s.d.line(q, fill=fill, width=max(1, round(w * D)), joint="curve")
        r = w * D / 2
        for a in (q[0], q[-1]):
            s.d.ellipse((a[0] - r, a[1] - r, a[0] + r, a[1] + r), fill=fill)

    def disc(s, x, y, r, fill=255):
        a, b = s.p(x, y)
        s.d.ellipse((a - r * D, b - r * D, a + r * D, b + r * D), fill=fill)

    def arr(s):
        return np.asarray(s.im, np.float32) / 255


def sample(a, box, x, y):
    x0, x1, y0, y1 = box
    u = np.clip((x - x0) * D - .5, 0, a.shape[1] - 1.01)
    v = np.clip((y1 - y) * D - .5, 0, a.shape[0] - 1.01)
    iu, iv = u.astype(int), v.astype(int)
    fu, fv = u - iu, v - iv
    if a.ndim == 3:
        fu, fv = fu[:, None], fv[:, None]
    return (a[iv, iu] * (1 - fu) + a[iv, iu + 1] * fu) * (1 - fv) + (a[iv + 1, iu] * (1 - fu) + a[iv + 1, iu + 1] * fu) * fv


def cbm_logo(c, x, y, h, fill=255):
    """The C= mark, h mm high, centred on the whole mark."""
    r = h / 2
    cx = x - h * .14
    c.disc(cx, y, r, fill)
    c.disc(cx, y, r * .5, 0)
    c.poly([(cx + r * .32, y + r * 1.1), (cx + r * 1.1, y + r * 1.1), (cx + r * 1.1, y - r * 1.1), (cx + r * .32, y - r * 1.1)], 0)
    g = r * .055
    a, b, t = cx + r * .42, cx + r * 1.42, r * .44
    c.poly([(a, y + g), (a, y + t), (b, y + t), (b - t * .95, y + g)], fill)
    c.poly([(a, y - g), (a, y - t), (b, y - t), (b - t * .95, y - g)], fill)


def wide_text(c, t, x0, x1, y0, h, sw, fill=255):
    """The rounded wide lettering of the badge, x-height h."""
    W = dict(c=1, o=1, m=1.5, d=1, r=.72, e=1)
    W.update({"6": 1, "4": 1.08})
    gap = .16
    tot = sum(W[k] for k in t) + gap * (len(t) - 1)
    k_ = (x1 - x0) / tot
    x = x0
    s = sw / 2

    def rr(a, b, lo, hi, r, start, end):
        """Part of a rounded rectangle outline, by perimeter angle fraction."""
        pts = []
        for (cx, cy, a0) in ((b - r, hi - r, 0), (a + r, hi - r, 90), (a + r, lo + r, 180), (b - r, lo + r, 270)):
            for i in range(9):
                an = np.radians(a0 + 90 * i / 8)
                pts.append((cx + r * np.cos(an), cy + r * np.sin(an)))
        return pts[start:end]

    for ch in t:
        w = W[ch] * k_
        a, b, lo, hi = x + s, x + w - s, y0 + s, y0 + h - s
        r = min((hi - lo) / 2, (b - a) / 2) * .92
        mid = (lo + hi) / 2
        L_ = lambda pts: c.line(pts, sw, fill)
        if ch == "c":
            q = rr(a, b, lo, hi, r, 0, 36)
            L_([(b, hi)] + q[8:28] + [(b, lo)])
        elif ch == "o":
            q = rr(a, b, lo, hi, r, 0, 36)
            L_(q + [q[0]])
        elif ch == "d":
            q = rr(a, b, lo, hi, r, 0, 36)
            L_(q + [q[0]])
            L_([(b, lo), (b, y0 + h * 1.32 - s)])
        elif ch == "e":
            q = rr(a, b, lo, hi, r, 0, 36)
            L_([(a, mid), (b, mid)] + q[:28] + [(b, lo)])
        elif ch == "r":
            L_([(a, lo), (a, hi)])
            L_([(a, hi - r * .9), (a + r * .4, hi - r * .15), (a + r, hi), (b, hi)])
        elif ch == "m":
            r2 = r * .7
            m = (a + b) / 2
            L_([(a, lo), (a, hi)])
            for p, q in ((a, m), (m, b)):
                L_([(p, hi - r2 * .3), (p + r2 * .5, hi), (q - r2 * .6, hi), (q - r2 * .12, hi - r2 * .3), (q, hi - r2), (q, lo)])
        elif ch == "6":
            q = rr(a, b, lo, lo + (hi - lo) * .62, (hi - lo) * .3, 0, 36)
            L_(q + [q[0]])
            q = rr(a, b, lo, hi, (hi - lo) * .4, 5, 24)
            L_([(b - s, hi)] + q[4:])
        elif ch == "4":
            xx = b - (b - a) * .22
            L_([(xx, lo), (xx, hi), (a, lo + (hi - lo) * .3), (b, lo + (hi - lo) * .3)])
        x += w + gap * k_


def key_decals(row, top, front, w):
    """Masks for a key's top (x, y) and front (x, z)."""
    hw = w * L.U / 2
    t = Canvas(-hw, hw, -10, 10)
    f = Canvas(-hw, hw, -5, 15)
    y = sum(L.CAP_Y) / 2
    fz = L.CAP_Z[row][0] - 3.5  # centre of the front legend
    if top:
        k, *a = top
        if k == "one" and a[0] in "\u2190\u2191":
            up = a[0] == "\u2191"
            q = lambda u, v: (v, y + u) if up else (-u, y + v)
            t.line([q(-2.4, 0), q(1.6, 0)], .6)
            t.poly([q(2.7, 0), q(1.0, 1.15), q(1.0, -1.15)])
        elif k == "one":
            t.glyph(a[0], 0, y + .1, 4.6)
        elif k == "num":
            t.glyph(a[0], 0, y + (3.0 if a[0] in "\"'" else 2.5), 4.0 if a[0] in "\"'" else 3.5)
            t.glyph(a[1], 0, y - 2.2, 3.9)
        elif k == "pun":
            t.glyph(a[0], 0, y + 2.4, 3.4 if a[0] == "?" else 4.8)
            t.glyph(a[1], 0, y - 2.0, 4.4, .09)
        elif k == "two":
            for s, yy in zip(a, (y + 2.1, y - 1.9)):
                t.text(s, 0, yy, 2.85, .5 if len(s) < 4 else .22, 1 if len(s) < 4 else .95)
        elif k == "wide":
            t.text(a[0], 0, y + .1, 3.5, a[1])
        elif k == "fn":
            t.glyph("\ue001", -3.4, y, 3.7)
            t.glyph(a[0], 3.4, y, 3.7)
        elif k == "cbm":
            cbm_logo(t, 0, y + .2, 4.6)
        elif k == "crsr":
            t.text("CRSR", 0, y, 2.35, .4)
            for sg in (1, -1):
                def pt(p, q):  # along the arrow, across it
                    if a[0] == "v":
                        return (q, y + sg * (p + 1.65))
                    return (-sg * (p + .1), y + sg * 2.6 + q)
                ln = 2.0 if a[0] == "v" else 1.7
                for q in (-.4, .4):
                    t.line([pt(0 if a[0] == "v" else -1.5, q), pt(ln - .55, q)], .28)
                t.line([pt(ln - 1.0, -1.0), pt(ln, 0), pt(ln - 1.0, 1.0)], .3)
    if front:
        k, *a = front
        if k == "txt":
            if len(a) == 1:
                f.text(a[0], 0, fz, 3.1, .45)
            else:
                f.text(a[0], 0, fz + 1.3, 1.9, .5)
                f.text(a[1], 0, fz - 1.3, 1.9, .5)
        elif k == "gfx":
            f.glyph(a[0], -2.4, fz, 3.6, .05)
            f.glyph(a[1], 2.4, fz, 3.6, .05)
        elif k == "pi":
            f.glyph("\u03c0", 0, fz, 3.5)
        elif k == "fn":
            f.glyph("\ue001", -3.4, fz, 3.4)
            f.glyph(a[0], 3.4, fz, 3.4)
    return t, f


def badge_decal():
    x0, x1, cy, h = L.BADGE
    b = (x0 - 1, x1 + 1, cy - h - 1, cy + h + 1)
    c = Canvas(*b)
    cbm_logo(c, -172.6, cy, 5.8)
    wide_text(c, "commodore", -167.4, -120.4, cy - 2.1, 3.9, .95)
    wide_text(c, "64", -85.4, -71.2, cy - 2.7, 5.4, 1.2)
    m = c.arr()
    col = np.zeros(m.shape + (3,), np.float32)
    col[:] = srgb(142, 136, 126)
    ys = cy + h + 1 - (np.arange(m.shape[0]) + .5) / D
    xs = x0 - 1 + (np.arange(m.shape[1]) + .5) / D
    inx = (xs > -118) & (xs < -88)
    for i, s in enumerate(((203, 62, 58), (222, 122, 48), (232, 204, 70), (98, 160, 72), (74, 146, 200))):
        t = cy + 3.95 - i * 1.6
        col[np.ix_((ys < t) & (ys > t - 1.2), inx)] = srgb(*s)
    col = col * (1 - m[..., None]) + srgb(236, 236, 233) * m[..., None]
    return b, col, m


def pill_decal():
    x0, x1, cy, h = L.PILL
    b = (x0 - 1, x1 + 1, cy - h - 1, cy + h + 1)
    c = Canvas(*b)
    c.text("POWER", 145.8, cy, 2.5, .1, 1.35, bold=.22)
    m = c.arr()
    return b, srgb(142, 136, 126) * (1 - m[..., None]) + srgb(236, 236, 233) * m[..., None], m


def side_decal():
    """Right hand recess in (y, z): faint labels and pin holes."""
    y0, y1, z0, z1 = L.PANEL
    b = (y0, y1, z0, z1)
    c = Canvas(*b)
    for i, y in enumerate(L.JOY):
        c.text("CONTROL", y, 28.6, 1.7, .25, 1.1)
        c.text(f"PORT {i + 1}", y, 25.9, 1.7, .25, 1.1)
    c.text("ON", L.SWITCH_Y, 27.6, 1.7, .25, 1.1)
    c.text("POWER", L.DIN_Y, 29.6, 1.5, .25, 1.1)
    h = Canvas(*b)
    for a in (0, 45, 90, 135, 180, 225, 270):
        an = np.radians(a - 45)
        h.line([(L.DIN_Y + r * np.cos(an), L.PORT_Z + 2 + r * np.sin(an)) for r in (3.3, 5.3)], .95)
    h.disc(L.DIN_Y, L.PORT_Z + 2, .8)
    return b, c.arr(), h.arr()


def rear_din_decal():
    b = (-12, 12, -12, 12)
    out = []
    for n in (8, 6):
        h = Canvas(*b)
        for i in range(n - 1):
            an = np.radians(-40 + 260 / (n - 2) * i)
            x, y = 4.4 * np.cos(an), 4.4 * np.sin(an)
            h.line([(x * .85, y * .85), (x * 1.15, y * 1.15)], .8)
        h.disc(0, 0, .8)
        h.poly([(-1.3, 6), (1.3, 6), (1.3, 8), (-1.3, 8)])
        out.append(h.arr())
    return b, out


def under_decal():
    """Underside in (-x, y), so it reads right from below: slots and label."""
    b = (-205, 205, 0, 205)
    global D
    keep, D = D, 12
    s = Canvas(*b)
    for x0, x1, n, y0, y1 in ((153.6, 20.6, 23, 162, 190), (155.5, 33, 21, 102, 131.5), (158, 20.6, 23, 40.5, 72)):
        for i in range(n):
            x = -(x0 + (x1 - x0) * i / (n - 1))
            s.line([(x, y0 + 1), (x, y1 - 1)], 2.1)
    for x0, x1 in ((169, 98.5), (85.5, 15), (-16.5, -86.5), (-99.5, -170.5)):
        for y in (21, 15.6, 10.2):
            s.line([(-x0 + 1, y), (-x1 - 1, y)], 1.9)
    for x, y in L.SCREWS:
        s.disc(-x, y, 3.0)
    x0, x1, y0, y1 = -L.LABEL[1], -L.LABEL[0], L.LABEL[2], L.LABEL[3]
    l = Canvas(*b)
    l.poly([(x0 + 1.6, y0 + 1.6), (x1 - 1.6, y0 + 1.6), (x1 - 1.6, y1 - 1.6), (x0 + 1.6, y1 - 1.6)])
    cx = (x0 + x1) / 2
    ink = Canvas(*b)
    cbm_logo(ink, x0 + 9, y1 - 6.6, 6.6)
    wide_text(ink, "commodore", x0 + 16.5, x1 - 5, y1 - 7.8, 2.0, .55)
    ink.text("C 64", cx, y1 - 14.2, 3.3, .2, 1.2)
    ink.text("COMPUTER", cx, y1 - 18.9, 1.5, .5, 1.2)
    ink.text("5 V =   9 V ~   15 W", cx, y1 - 23.9, 2.3, .1, 1.1)
    ink.text("SER.NO. 006464", cx, y1 - 29.2, 2.3, .2, 1.1)
    ink.text("MADE IN W.-GERMANY", cx, y1 - 34.6, 1.8, .15, 1.2)
    for dy in (11.2, 17.2, 20.9, 26.7, 32):
        ink.line([(x0 + 2, y1 - dy), (x1 - 2, y1 - dy)], .25)
    r = b, s.arr(), l.arr() * (1 - ink.arr()), D
    D = keep
    return r + ((x0, x1, y0, y1),)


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

    # ---- case
    k = np.where(is_("case"))[0]
    p, n = pos[k], nrm[k]
    c = np.broadcast_to(CASE, (len(k), 3)).copy()
    grain = .6 * noise(p, .42, 1) + .4 * noise(p, .22, 2)
    under = step(-.2, -.35, n[:, 2]) * (p[:, 2] < 9) * (p[:, 1] < 191)
    hh = grain * .016
    blot = noise(p, 38, 3) + .5 * noise(p, 13, 4)
    c *= (1 + .012 * blot + .012 * grain)[:, None]
    r = .53 + .04 * blot + .05 * grain
    # Panel outline
    hw, y0, y1, rad = L.OUTLINE
    dx, dy = np.abs(p[:, 0]) - (hw - rad), np.abs(p[:, 1] - (y0 + y1) / 2) - ((y1 - y0) / 2 - rad)
    sd = np.hypot(np.maximum(dx, 0), np.maximum(dy, 0)) + np.minimum(np.maximum(dx, dy), 0) - rad
    ln = (1 - step(.2, .5, np.abs(sd))) * (n[:, 2] > .8) * (p[:, 2] > 45)
    # Seam between the halves
    inside = (np.abs(p[:, 0]) < 198) & (p[:, 1] > 3) & (p[:, 1] < 197)
    sm = (1 - step(.22, .5, np.abs(p[:, 2] - L.SEAM_Z))) * (np.abs(n[:, 2]) < .5) * ~inside
    hh -= .35 * ln + .4 * sm
    c = c * (1 - np.outer(ln, [.16, .24, .36]) - .62 * sm[:, None])
    # Groove floors are a little darker than open plastic
    gd = np.min([np.abs(p[:, 1] - y) for y in L.GROOVES], 0)
    gr = (gd < .87) & (p[:, 2] > 65) & ((p[:, 2] < 71.9) | (gd > .84))
    c[gr] *= np.array([1.0, .945, .82], np.float32)
    aoe[k[gr]] = .06
    # Handling: slightly polished, slightly grubby front lip
    lip = step(16, 4, p[:, 1]) * step(24, 44, p[:, 2])
    r -= .07 * lip
    # Underside slots, screw holes and label
    b, slot, lab, dd, lb = under_decal()
    global D
    keep, D = D, dd
    u = np.where(under > 0)[0]
    q = p[u]
    s = sample(slot, b, -q[:, 0], q[:, 1])
    c[u] = c[u] * (1 - s[:, None]) + srgb(20, 18, 16) * s[:, None]
    hh[u] -= .8 * s
    il = (-q[:, 0] > lb[0]) & (-q[:, 0] < lb[1]) & (q[:, 1] > lb[2]) & (q[:, 1] < lb[3])
    v = sample(lab, b, -q[il, 0], q[il, 1])[:, None]
    c[u[il]] = srgb(38, 34, 34) * (1 - v) + srgb(205, 208, 212) * v
    r[u[il]], hh[u[il]] = .35, .05
    D = keep
    col[k], rough[k], h[k] = c, r, hh

    # ---- well: the case's own thickness shows at the top of the walls
    k = np.where(is_("well"))[0]
    p = pos[k]
    dz = p[:, 2] - L.plate_z(p[:, 1])
    v = step(-2.6, -2.3, dz) * (p[:, 1] < 135)
    v = np.maximum(v, (p[:, 1] > 135) * step(69.6, 69.9, p[:, 2]))
    col[k] = col[k] * (1 - v[:, None]) + CASE * .9 * v[:, None]

    # ---- labels
    for name, dec in (("badge", badge_decal), ("pill", pill_decal)):
        k = np.where(is_(name))[0]
        b, img, m = dec()
        p, n = pos[k], nrm[k]
        flat = n[:, 2] > .8
        v = sample(m, b, p[:, 0], p[:, 1])
        c = sample(img, b, p[:, 0], p[:, 1])
        c[~flat] = CASE * .92
        col[k] = c
        rough[k] = np.where(flat, .42 - .14 * v, .55)
        metal[k] = 0
        soft = np.asarray(Image.fromarray((m * 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(3)), np.float32) / 255
        h[k] = np.where(flat, +.12 * sample(soft, b, p[:, 0], p[:, 1]) + .004 * noise(p, .12, 9), 0)

    # ---- right hand ports
    b, txt, holes = side_decal()
    k = np.where(is_("panel"))[0]
    p = pos[k]
    v = sample(txt, b, p[:, 1], p[:, 2]) * (nrm[k][:, 0] > .8)
    col[k] = col[k] * (1 - v[:, None]) + srgb(128, 134, 140) * v[:, None]
    wall = nrm[k][:, 0] < .5
    col[k[wall]] = CASE * .93
    h[k] = .006 * noise(p, .3, 5)
    k = np.where(is_("black") & (pos[:, 0] > 190) & (nrm[:, 0] > .8))[0]
    p = pos[k]
    v = sample(holes, b, p[:, 1], p[:, 2]) * (np.abs(p[:, 1] - L.DIN_Y) < 7)
    col[k] *= (1 - .85 * v)[:, None]
    col[k] += ((np.abs(p[:, 1] - L.DIN_Y) < 7) * (1 - v) * .07)[:, None]
    h[k] -= .5 * v
    # ---- rear DINs
    b, din = rear_din_decal()
    for x, a in zip(L.REAR_DIN, din):
        k = np.where(is_("black") & (np.abs(pos[:, 0] - x) < 7.5) & (pos[:, 1] > 200) & (nrm[:, 1] > .8))[0]
        p = pos[k]
        v = sample(a, b, -(p[:, 0] - x), p[:, 2] - L.REAR_DIN_Z)
        rr = np.hypot(p[:, 0] - x, p[:, 2] - L.REAR_DIN_Z)
        ring = step(.3, .1, np.abs(rr - 6.4))
        col[k] = (srgb(36, 36, 38) * (1 - .85 * np.maximum(v, ring * .7))[:, None])
        h[k] -= .5 * v + .2 * ring
    # RF jack bore
    k = np.where(is_("brown"))[0]
    rr = np.hypot(pos[k][:, 0] - L.RF[0], pos[k][:, 2] - L.RF[1])
    col[k] *= (1 - .95 * step(1.75, 1.55, rr))[:, None]
    # Slotted front of the expansion connector
    k = np.where(is_("black") & (pos[:, 1] < 189) & (pos[:, 1] > 160))[0]
    col[k] *= (.35 + .65 * (np.abs((pos[k][:, 0] / 2.54) % 1 - .5) > .2))[:, None]
    # ---- edge connector fingers
    k = np.where(is_("pcb"))[0]
    p = pos[k]
    f = (np.abs((p[:, 0] / 3.96) % 1 - .5) < .3) & (np.abs(nrm[k][:, 2]) > .5) & (p[:, 1] < 201)
    col[k[f]], metal[k[f]], rough[k[f]] = srgb(150, 122, 62), .8, .35

    # ---- keys
    for ki, (name, row, ku, wd, top, front) in enumerate(L.KEYS):
        k = np.where(obj == names.index("Key_" + name))[0]
        p, n = pos[k], nrm[k]
        grey = name[0] == "F" and len(name) > 1
        base = GREY if grey else DARK
        tp = step(.72, .88, n[:, 2]) * (p[:, 2] > 8)
        gn = noise(p, .2, 7)
        c = base * (1 + .14 * tp + .1 * gn * tp + .02 * noise(p, 6, 8))[:, None]
        r = .36 + .13 * tp + .03 * gn
        hh = .012 * gn * tp
        # Worn shine where fingers land
        d2 = (p[:, 0] / (wd * 5)) ** 2 + ((p[:, 1] - 2.1) / 5) ** 2
        r -= .07 * tp * np.exp(-1.5 * d2)
        fz = L.CAP_Z[row][0] - 3.5
        t_, f_ = key_decals(row, top, front, wd)
        v = sample(t_.arr(), t_.b, p[:, 0], p[:, 1]) * (n[:, 2] > .7)
        vf = sample(f_.arr(), f_.b, p[:, 0], fz + (p[:, 2] - fz) * 1.15) * (n[:, 1] < -.5) * (n[:, 2] < .7)
        v, vf = v[:, None], vf[:, None]
        c = c * (1 - v) + LEGEND * v
        c = c * (1 - vf) + LEGEND_F * vf
        # Fade out below the plate, where the occlusion of a pressed key would be
        c *= (.45 + .55 * step(-4.5, 0, p[:, 2]))[:, None]
        col[k], rough[k], h[k] = c, r, hh
        aoe[k] = .3 * (1 - np.maximum(v, vf)[:, 0])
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
    sv(C, "c64_basecolor.png")
    sv(orm, "c64_orm.png")
    sv(nm * .5 + .5, "c64_normal.png")


main()
