"""Paint the 1541's textures: python3 make_textures.py <workdir>
Each chart is drawn as it is seen, in mm from its lower left corner."""

import math
import os
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import layout as L
from atlas import PAD

WORK = sys.argv[1]
N, SS = L.SIZE, 2
RECTS, _ = L.pack()
FONTS = "/usr/share/fonts/liberation/Liberation%s.ttf"
RNG = np.random.default_rng(1541)

# colour, roughness, metal
CASE = ((197, 189, 169), .58, 0)
SHADOW = ((58, 54, 47), .8, 0)
PLATE = ((124, 117, 111), .38, 0)
SILVER = ((226, 226, 221), .3, 0)
INK = ((50, 46, 46), .4, 0)
BLACK = ((27, 27, 28), .55, 0)
GLOSS = ((20, 20, 21), .22, 0)
DARK = ((4, 4, 4), .9, 0)
SLOT = ((62, 62, 64), .8, 0)
RUBBER = ((36, 36, 37), .85, 0)
GREY = ((150, 150, 148), .5, 0)
FOIL = ((205, 205, 200), .32, .6)
PAPER = ((214, 214, 208), .5, 0)
PRINT = ((22, 22, 22), .5, 0)
WHITE = ((232, 232, 226), .5, 0)
METAL = ((180, 180, 176), .3, 1)
RING = ((40, 40, 41), .4, 0)
LED_POWER = ((24, 92, 34), .12, 0)
LED_DRIVE = ((96, 14, 12), .15, 0)
RAINBOW = ((226, 62, 74), (240, 150, 50), (245, 226, 92), (110, 200, 72), (70, 198, 235))

COLOR = np.zeros((N, N, 3), np.float32)
COLOR[:] = CASE[0]
RM = np.zeros((N, N, 2), np.float32)
RM[..., 0] = CASE[1] * 255
HEIGHT = np.zeros((N, N), np.float32)  # mm
MPP = np.ones((N, N), np.float32)
FLAT_AO = {}


class Mask:
    """A stencil addressed in mm, y up."""

    def __init__(s, size, k):
        s.im, s.k = Image.new("L", size, 0), k
        s.d = ImageDraw.Draw(s.im)

    def p(s, x, y):
        return (x * s.k, s.im.height - y * s.k)

    def box(s, x0, y0, x1, y1, r=0, fill=255):
        (a, b), (c, d) = s.p(x0, y1), s.p(x1, y0)
        s.d.rounded_rectangle((a, b, c, d), radius=r * s.k, fill=fill)
        return s

    def disc(s, x, y, r, fill=255):
        a, b = s.p(x, y)
        s.d.ellipse((a - r * s.k, b - r * s.k, a + r * s.k, b + r * s.k), fill=fill)
        return s

    def poly(s, pts, fill=255):
        s.d.polygon([s.p(*q) for q in pts], fill=fill)
        return s

    def line(s, pts, w, fill=255, cap=True):
        q = [s.p(*a) for a in pts]
        s.d.line(q, fill=fill, width=max(1, round(w * s.k)), joint="curve")
        r = w * s.k / 2
        for a in (q[0], q[-1]) if cap else ():
            s.d.ellipse((a[0] - r, a[1] - r, a[0] + r, a[1] + r), fill=fill)
        return s

    def text(s, x, y, t, cap, font="Sans-Regular", anchor="m", width=None, bold=0.0):
        """Capitals cap mm high with their middle at y; squeezed to a width if one is given."""
        f = ImageFont.truetype(FONTS % font, 300)
        b = f.getbbox("H")
        l, _, r, _ = f.getbbox(t)
        k = cap * s.k / (b[3] - b[1])
        tmp = Image.new("L", (r - l + 60, 520), 0)
        ImageDraw.Draw(tmp).text((30 - l, 260 - (b[1] + b[3]) / 2), t, font=f, fill=255, stroke_width=round(bold * s.k / k))
        w = (r - l + 60) * k if width is None else width * s.k * (r - l + 60) / (r - l)
        tmp = tmp.resize((max(1, round(w)), max(1, round(520 * k))), Image.LANCZOS)
        px, py = s.p(x, y)
        px -= {"m": tmp.width / 2, "l": 30 * tmp.width / (r - l + 60), "r": tmp.width - 30 * tmp.width / (r - l + 60)}[anchor]
        s.im.paste(255, (round(px), round(py - tmp.height / 2)), tmp)
        return s

    def moved(s, dx, dy):
        m = Mask(s.im.size, s.k)
        m.im.paste(s.im, (round(dx * s.k), round(-dy * s.k)))
        return m


def cbm_mark(m, x, y, h):
    """The C= mark, h mm high."""
    r = h / 2
    cx = x - h * .14
    m.disc(cx, y, r)
    m.disc(cx, y, r * .5, 0)
    m.poly([(cx + r * .32, y + r * 1.1), (cx + r * 1.1, y + r * 1.1), (cx + r * 1.1, y - r * 1.1), (cx + r * .32, y - r * 1.1)], 0)
    g = r * .055
    a, b, t = cx + r * .42, cx + r * 1.42, r * .44
    m.poly([(a, y + g), (a, y + t), (b, y + t), (b - t * .95, y + g)])
    m.poly([(a, y - g), (a, y - t), (b, y - t), (b - t * .95, y - g)])


def wide_text(m, t, x0, x1, y0, h, sw):
    """The badge's rounded wide lettering, from the baseline y0 to the height h."""
    W = dict(c=1, o=1, m=1.5, d=1, r=.72, e=1)
    W.update({"1": .62, "5": 1.12, "4": 1.2, "I": .0})
    gap = .16 if t.isalpha() else .2
    k_ = (x1 - x0 - sw * t.count("I")) / (sum(W[k] for k in t) + gap * (len(t) - 1))
    x, s = x0, sw / 2

    def rr(a, b, lo, hi, r):
        pts = []
        for (cx, cy, a0) in ((b - r, hi - r, 0), (a + r, hi - r, 90), (a + r, lo + r, 180), (b - r, lo + r, 270)):
            pts += [(cx + r * math.cos(math.radians(a0 + 90 * i / 8)), cy + r * math.sin(math.radians(a0 + 90 * i / 8))) for i in range(9)]
        return pts

    for ch in t:
        w = W[ch] * k_ + (sw if ch == "I" else 0)
        a, b, lo, hi = x + s, x + w - s, y0 + s, y0 + h - s
        r = min((hi - lo) / 2, (b - a) / 2) * .92
        mid = (lo + hi) / 2
        go = lambda pts: m.line(pts, sw)
        if ch in "code":
            q = rr(a, b, lo, hi, r)
        if ch == "c":
            go([(b, hi)] + q[8:28] + [(b, lo)])
        elif ch == "o":
            go(q + [q[0]])
        elif ch == "d":
            go(q + [q[0]])
            go([(b, lo), (b, y0 + h * 1.32 - s)])
        elif ch == "e":
            go([(a, mid), (b, mid)] + q[:28] + [(b, lo)])
        elif ch == "r":
            go([(a, lo), (a, hi)])
            go([(a, hi - r * .9), (a + r * .4, hi - r * .15), (a + r, hi), (b, hi)])
        elif ch == "m":
            r2, c = r * .7, (a + b) / 2
            go([(a, lo), (a, hi)])
            for p, q in ((a, c), (c, b)):
                go([(p, hi - r2 * .3), (p + r2 * .5, hi), (q - r2 * .6, hi), (q - r2 * .12, hi - r2 * .3), (q, hi - r2), (q, lo)])
        elif ch == "1":
            go([(a - s * .6, hi - (hi - lo) * .34), (b, hi), (b, lo)])
        elif ch == "I":
            go([(a, hi), (a, lo)])
        elif ch == "5":
            top = mid + s * .7
            rb = (top - lo) / 2
            arc = [(b - rb + rb * math.cos(math.radians(v)), lo + rb + rb * math.sin(math.radians(v))) for v in range(90, -91, -15)]
            go([(b - s * .3, hi), (a, hi), (a, top)] + arc + [(a, lo)])
        elif ch == "4":
            xx, bar = b - (b - a) * .2, lo + (hi - lo) * .3
            go([(xx, lo), (xx, hi)])
            go([(xx - s, hi), (a, bar), (b + s * .6, bar)])
        x += w + gap * k_


class Face:
    def __init__(s, chart, mat=CASE):
        s.chart, s.r = chart, RECTS[chart]
        w, h = s.r.size()
        w, h = (h, w) if s.r.rot else (w, h)
        s.size = (w - 2 * PAD, h - 2 * PAD)
        s.k = SS / s.r.mpp
        s.big = (s.size[0] * SS, s.size[1] * SS)
        s.col = Image.new("RGB", s.big, mat[0])
        s.rm = Image.new("RGB", s.big, (round(mat[1] * 255), round(mat[2] * 255), 0))
        s.h = Image.new("F", s.big, 0.0)

    def mask(s):
        return Mask(s.big, s.k)

    def put(s, m, mat=None, h=None, soft=0.0, share=1.0):
        """Through the stencil: a material, and a height in mm. `soft` blurs the stencil for the height, in mm."""
        im = m.im
        if mat:
            a = im if share == 1 else im.point(lambda v: round(v * share))
            s.col.paste(mat[0], (0, 0), a)
            s.rm.paste((round(mat[1] * 255), round(mat[2] * 255), 0), (0, 0), a)
        if h is not None:
            a = im.filter(ImageFilter.GaussianBlur(soft * s.k)) if soft else im
            s.h = Image.fromarray(np.asarray(s.h) + np.asarray(a, np.float32) / 255 * h)

    def box(s, x0, y0, x1, y1, mat=None, h=None, r=0, soft=0.0, share=1.0):
        s.put(s.mask().box(x0, y0, x1, y1, r), mat, h, soft, share)

    def disc(s, x, y, r, mat=None, h=None, soft=0.0, share=1.0):
        s.put(s.mask().disc(x, y, r), mat, h, soft, share)

    def text(s, x, y, t, cap, mat, **kw):
        s.put(s.mask().text(x, y, t, cap, **kw), mat)

    def grain(s, amount, size=.35, tone=.005):
        """Moulded plastic: bumps in the height, and a little unevenness in the colour."""
        w, h = s.size
        n = RNG.normal(0, 1, (h, w)).astype(np.float32)
        im = Image.fromarray(np.clip(n * 40 + 128, 0, 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(size / s.r.mpp))
        a = np.asarray(im.resize(s.big, Image.BICUBIC), np.float32) - 128
        s.h = Image.fromarray(np.asarray(s.h) + a / max(a.std(), 1e-6) * amount)
        low = Image.fromarray(RNG.integers(0, 255, (max(2, h // 60), max(2, w // 60)), np.uint8)).resize(s.big, Image.BICUBIC)
        c = np.asarray(s.col, np.float32) * (1 + (np.asarray(low, np.float32)[..., None] / 255 - .5) * 2 * tone)
        s.col = Image.fromarray(np.clip(c, 0, 255).astype(np.uint8))

    def done(s):
        r = s.r
        for src, dst in ((s.col, COLOR), (s.rm, RM), (s.h, HEIGHT)):
            im = src.resize(s.size, Image.BOX)
            if r.rot:
                im = im.transpose(Image.ROTATE_90)
            a = np.asarray(im, np.float32)
            a = a[..., :dst.shape[2]] if dst.ndim == 3 else a
            a = np.pad(a, ((PAD, PAD), (PAD, PAD)) + ((0, 0),) * (a.ndim - 2), mode="edge")
            dst[r.y:r.y + a.shape[0], r.x:r.x + a.shape[1]] = a
            MPP[r.y:r.y + a.shape[0], r.x:r.x + a.shape[1]] = r.mpp


def front():
    f = Face("front")
    X = lambda x: x + L.HW
    f.grain(.02)
    f.box(0, L.SEAM - .9, L.W, L.SEAM + .1, SHADOW, h=-1.0, soft=.15)
    f.box(0, L.SEAM - 3.2, L.W, L.SEAM - .9, SHADOW, share=.16)
    x0, x1, z0, z1 = L.BADGE
    f.box(X(x0) - .35, z0 - .35, X(x1) + .35, z1 + .35, SHADOW, h=-.35, r=L.BADGE_R + .35, soft=.1, share=.5)
    f.box(X(x0), z0, X(x1), z1, PLATE, h=.2, r=L.BADGE_R, soft=.08)
    # The plate is brushed along its length
    w, h = f.big
    brush = RNG.normal(0, 1, (h, 1)).astype(np.float32).repeat(w, 1) * .5 + RNG.normal(0, 1, (h, w // 48 + 1)).astype(np.float32).repeat(48, 1)[:, :w] * .5
    plate = np.asarray(f.mask().box(X(x0), z0, X(x1), z1, L.BADGE_R).im, np.float32)[..., None] / 255
    c = np.asarray(f.col, np.float32)
    f.col = Image.fromarray(np.clip(c * (1 + brush[..., None] * .022 * plate), 0, 255).astype(np.uint8))
    a, b, top, pitch, thick = L.RAINBOW
    for i, c in enumerate(RAINBOW):
        z = top - i * pitch
        f.box(X(a), z - thick / 2, X(b), z + thick / 2, (c, .45, 0), h=.03)
    m = f.mask()
    cbm_mark(m, X(L.MARK[0]), L.MARK[1], L.MARK[2])
    a, b, base, xh, sw = L.WORD
    wide_text(m, "commodore", X(a), X(b), base, xh, sw)
    f.put(m, SILVER, h=.04)
    m = f.mask()
    a, b, base, xh, sw = L.MODEL
    wide_text(m, "154I", X(a), X(b), base, xh, sw)
    f.put(m.moved(-.28, .1), SILVER, share=.8)
    f.put(m, INK, h=.05)
    x, z, lens, ring = L.POWER_LED
    f.disc(X(x), z, ring, RING, h=.5, soft=.15)
    f.disc(X(x), z, lens + .15, DARK, h=-.8)
    f.done()


def bezel():
    f = Face("bezel", BLACK)
    X, Z = lambda x: x - L.BEZEL[0], lambda z: z - L.BEZEL[2]
    f.grain(.012, .25, .03)
    a, b, c, e = L.ARROW
    f.put(f.mask().poly([(X(a), Z((c + e) / 2)), (X(b), Z(c)), (X(b), Z(e))]), GREY)
    a, b, c, e = L.DRIVE_LED
    f.box(X(a) - .4, Z(c) - .4, X(b) + .4, Z(e) + .4, DARK, h=-.5)
    f.done()


def vents(f, where, lo, hi, along):
    """Grooves across the chart at each of `where`, from lo to hi."""
    for y in where:
        q = (lo, y - L.VENTS[3] / 2, hi, y + L.VENTS[3] / 2) if along else (y - L.VENTS[3] / 2, lo, y + L.VENTS[3] / 2, hi)
        f.box(*q, SHADOW, h=-1.6, r=L.VENTS[3] / 2 * (not along), soft=.25, share=.38)


GROOVES = [L.VENTS[0] + L.VENTS[1] * i for i in range(L.VENTS[2])]


def top():
    f = Face("top")
    f.grain(.02)
    vents(f, GROOVES, -5, L.W + 5, True)
    x, y, w, h = L.EMBLEM
    x += L.HW
    m = f.mask().box(x - w / 2, y - h / 2, x + w / 2, y + h / 2, 5.0)
    m.box(x - w / 2 + 1.1, y - h / 2 + 1.1, x + w / 2 - 1.1, y + h / 2 - 1.1, 3.9, fill=0)
    cbm_mark(m, x + .6, y, h * .62)
    f.put(m, SHADOW, h=-.5, soft=.2, share=.22)
    f.done()


def side(chart):
    f = Face(chart)
    f.grain(.02)
    P = (lambda y: y) if chart == "right" else (lambda y: L.D - y)
    vents(f, [P(y) for y in GROOVES], L.VENTS[4], L.H + 5, False)
    f.box(0, L.SEAM - .9, L.D, L.SEAM + .1, SHADOW, h=-1.0, soft=.15)
    f.box(0, L.SEAM - 3.0, L.D, L.SEAM - .9, SHADOW, share=.14)
    f.done()


def label(f, box, mat, r=1.2):
    x0, x1, z0, z1 = box
    f.box(x0, z0, x1, z1, mat, h=.08, r=r, soft=.05)
    return x0, z0, x1 - x0, z1 - z0


def back():
    f = Face("back")
    f.grain(.02)
    f.box(0, L.SEAM - .9, L.W, L.SEAM + .1, SHADOW, h=-1.0, soft=.15)
    for x, z in L.DIN:
        f.disc(x, z, L.DIN_R, DARK, h=-3.0, soft=.3)
        f.disc(x, z, L.DIN_R - 1.6, ((34, 34, 35), .6, 0))
        f.disc(x, z, L.DIN_R - 2.0, BLACK)
        for a in (0, 60, 120, 180, 240):
            f.disc(x + 3.6 * math.cos(math.radians(a + 30 * (a > 180) - 30 * (a == 0) + 0)), z - 3.6 * math.sin(math.radians(a)) + 1.2, .75, METAL)
        f.disc(x, z + .6, .75, METAL)
        f.box(x - 1.4, z - L.DIN_R + 1.6, x + 1.4, z - L.DIN_R + 3.2, ((34, 34, 35), .6, 0))
    # The switch's surround
    a, b, c, e, _ = L.SWITCH
    f.box(a - 1.2, c - 1.2, b + 1.2, e + 1.2, SHADOW, h=-.4, r=.8, share=.5)

    x, z, w, h = label(f, L.LABELS["fcc"], FOIL)
    for i, t in enumerate(("CERTIFIED TO COMPLY WITH CLASS B", "LIMITS PART 15 OF FCC RULES. SEE", "INSTRUCTIONS IF INTERFERENCE TO", "RADIO RECEPTION IS SUSPECTED.")):
        f.text(x + 2.6, z + h - 4.6 - i * 4.4, t, 2.5, PRINT, font="Sans-Bold", anchor="l", width=w - 5.2 if i < 3 else w - 12)

    x, z, w, h = label(f, L.LABELS["serial"], FOIL)
    f.box(x + 1.8, z + 1.8, x + w - 1.8, z + h - 1.8, PRINT, r=.4)
    f.box(x + 2.2, z + 2.2, x + w - 2.2, z + h - 2.2, FOIL, r=.3)
    for zz in (h - 8.8, h - 16.6, h - 21.8, h - 27.4):
        f.box(x + 2.0, z + zz - .15, x + w - 2.0, z + zz + .15, PRINT)
    m = f.mask()
    cbm_mark(m, x + 11.5, z + h - 5.5, 3.6)
    wide_text(m, "commodore", x + 14.6, x + w - 9, z + h - 6.9, 2.6, .78)
    f.put(m, PRINT)
    f.text(x + w / 2, z + h - 10.9, "Single Drive Floppy Disk", 1.9, PRINT, width=33)
    f.text(x + 12, z + h - 14.4, "Model", 2.6, PRINT, anchor="l")
    f.text(x + 27, z + h - 14.4, "1541", 3.0, PRINT, anchor="l")
    f.text(x + 4, z + h - 19.3, "Power", 2.1, PRINT, anchor="l")
    f.text(x + 15.5, z + h - 19.3, "220V~ 50Hz 30W", 2.1, PRINT, anchor="l")
    f.text(x + 4, z + h - 24.7, "Serial No.", 2.1, PRINT, anchor="l", width=12)
    f.text(x + 17, z + h - 24.7, "DA4 064128", 2.7, PRINT, anchor="l", width=23)
    for i, t in enumerate(("Attempted repair by", "unauthorized persons", "voids warranty.", "Made in Japan")):
        f.text(x + 4, z + h - 29.6 - i * 2.7, t, 1.5, PRINT, anchor="l")

    x, z, w, h = label(f, L.LABELS["warning"], PAPER)
    f.text(x + w / 2, z + h - 4.2, "WARNING", 2.5, PRINT)
    for i, t in enumerate(("FOR CONTINUED PROTECTION AGAINST", "FIRE, REPLACE ONLY WITH SAME TYPE", "AND RATINGS OF FUSE 250V 1.0A")):
        f.text(x + 2.4, z + h - 9.2 - i * 4.3, t, 2.3, PRINT, font="Sans-Bold", anchor="l", width=w - 4.8 if i < 2 else w - 9)

    x, z, w, h = label(f, L.LABELS["made"], FOIL)
    f.box(x + 1.5, z + 2.6, x + w - 1.5, z + h - 1.5, PRINT, r=.3)
    f.box(x + 1.8, z + 2.9, x + w - 1.8, z + h - 1.8, FOIL, r=.2)
    f.text(x + w / 2, z + h - 5.4, "FCC ID:BR97ID1541", 2.5, PRINT, width=33)
    m = f.mask()
    cbm_mark(m, x + 10.5, z + h - 10.6, 3.9)
    wide_text(m, "commodore", x + 13.8, x + w - 7.5, z + h - 12.1, 2.8, .85)
    f.put(m, PRINT)
    f.text(x + w / 2, z + h - 15.6, "MADE IN JAPAN", 1.7, PRINT)
    f.done()

    f = Face("block")
    f.grain(.02)
    w, h = L.BLOCK[1] - L.BLOCK[0], L.BLOCK[3] - L.BLOCK[2]
    a, b, c, e = (L.INLET[0] - L.BLOCK[0], L.INLET[1] - L.BLOCK[0], L.INLET[2] - L.BLOCK[2], L.INLET[3] - L.BLOCK[2])
    f.box(a - .8, c - .8, b + .8, e + .8, BLACK, r=2.6)
    f.put(f.mask().box(a, c, b, e, 2.0).poly([(a - 1, e + 1), (a + 3.2, e + 1), (a - 1, e - 3.2)], 0).poly([(b + 1, e + 1), (b - 3.2, e + 1), (b + 1, e - 3.2)], 0), DARK, h=-4.0, soft=.4)
    cx, cz = (a + b) / 2, (c + e) / 2
    for dx, dz in ((-7, -1.5), (7, -1.5), (0, 2.5)):
        f.box(cx + dx - .9, cz + dz - 2.6, cx + dx + .9, cz + dz + 2.6, METAL, h=2.0)
    f.box(0, L.SEAM - L.BLOCK[2] - .4, w, L.SEAM - L.BLOCK[2] + .1, SHADOW, h=-.5, soft=.1)
    f.done()

    f = Face("switch", BLACK)
    w, h = L.SWITCH[1] - L.SWITCH[0], L.SWITCH[3] - L.SWITCH[2]
    f.box(3.4, 8.4, w - 3.4, h - 8.4, GLOSS, h=-.6, r=.6, soft=.1)
    # The rocker: its lower half is pressed in
    m = f.mask().box(4.2, 9.2, w - 4.2, h - 9.2, .5)
    ramp = np.linspace(1, 0, f.big[1], dtype=np.float32)[:, None].repeat(f.big[0], 1)
    f.h = Image.fromarray(np.asarray(f.h) + np.asarray(m.im, np.float32) / 255 * (ramp * 2.4 - .2))
    f.text(w / 2, h - 4.4, "I-on", 2.6, WHITE, font="Sans-Bold", width=w - 5)
    f.text(w / 2, 4.2, "O-off", 2.6, WHITE, font="Sans-Bold", width=w - 4)
    f.done()

    f = Face("fuse", BLACK)
    r = L.FUSE[2]
    f.disc(r, r, r - 1.5, GLOSS, h=.3, soft=.2)
    f.put(f.mask().line([(r - 3.2, r), (r + 3.2, r)], 1.0, cap=False), DARK, h=-1.0)
    f.put(f.mask().line([(r, r - 2.2), (r, r + 2.2)], 1.0, cap=False), DARK, h=-1.0)
    arc = [(r + 6 * math.cos(math.radians(a)), r + 6 * math.sin(math.radians(a))) for a in range(40, 131, 6)]
    f.put(f.mask().line(arc, .7).poly([arc[-1], (arc[-1][0] + 2.4, arc[-1][1] + 1.2), (arc[-1][0] + 1.3, arc[-1][1] - 2.2)]), WHITE)
    f.text(r, r - 6.2, "FUSE", 1.7, WHITE, font="Sans-Bold")
    f.done()


def under():
    f = Face("under", ((182, 174, 155), .62, 0))
    f.grain(.02)
    for x in (41, 100, 159):
        for i in range(44):
            y = 52 + i * 6.0
            if abs(y - 187) > 9 and y < 318:
                f.box(x - 25, y - 1.3, x + 25, y + 1.3, SHADOW, h=-1.5, soft=.2, share=.85)
    f.disc(100, 187, 5.5, SHADOW, h=-.6, soft=.2, share=.3)
    for x, y in L.FEET:
        f.disc(L.HW - x, y, L.FOOT_R + 2.6, SHADOW, h=-.8, soft=.3, share=.35)
    f.done()


def main():
    front(), bezel(), top(), side("left"), side("right"), back(), under()
    for part, mat, ao in (("black", BLACK, .75), ("gloss", GLOSS, .9), ("dark", SLOT, .6), ("case", CASE, .85), ("rubber", RUBBER, .7),
                          ("led_power", LED_POWER, 1), ("led_drive", LED_DRIVE, 1)):
        Face(part, mat).done()
        FLAT_AO[part] = ao
    gx = (np.roll(HEIGHT, -1, 1) - np.roll(HEIGHT, 1, 1)) / (2 * MPP)
    gy = (np.roll(HEIGHT, -1, 0) - np.roll(HEIGHT, 1, 0)) / (2 * MPP)
    nm = np.stack([-gx, gy, np.ones_like(HEIGHT)], -1)
    half = lambda a: a.reshape(N // 2, 2, N // 2, 2, *a.shape[2:]).mean((1, 3))
    nm = half(nm / np.linalg.norm(nm, axis=-1, keepdims=True))
    nm /= np.linalg.norm(nm, axis=-1, keepdims=True)
    ao = np.clip(np.load(os.path.join(WORK, "ao.npy"))[::-1], 0, 1).copy()
    for part, v in FLAT_AO.items():
        r = RECTS[part]
        w, h = r.size()
        ao[r.y // 2:(r.y + h + 1) // 2, r.x // 2:(r.x + w + 1) // 2] = v
    big = ao.repeat(2, 0).repeat(2, 1)
    color = COLOR / 255 * (np.maximum(big, .02) ** .35)[..., None]
    orm = np.dstack([ao, half(RM[..., 0]) / 255, half(RM[..., 1]) / 255])
    out = os.path.join(HERE, "textures")
    sv = lambda a, n: Image.fromarray((np.clip(a, 0, 1) * 255 + .5).astype(np.uint8)).save(os.path.join(out, n), optimize=True)
    sv(color, "1541_basecolor.png")
    sv(orm, "1541_orm.png")
    sv(nm * .5 + .5, "1541_normal.png")


main()
