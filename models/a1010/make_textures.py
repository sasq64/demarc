"""Paint the Amiga 1010's textures: python3 make_textures.py <workdir>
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
FONTS = "/usr/share/fonts/%s"
RNG = np.random.default_rng(1010)

REGULAR, BOLD, BOLD_ITALIC = ("liberation/LiberationSans-%s.ttf" % k for k in ("Regular", "Bold", "BoldItalic"))
LIGHT, MONO = "gsfonts/URWGothic-Book.otf", "liberation/LiberationMono-Regular.ttf"

# colour, roughness, metal
CASE = ((211, 204, 188), .55, 0)
WALL = ((205, 198, 182), .55, 0)
SHADOW = ((120, 114, 102), .7, 0)
DARK = ((10, 10, 10), .9, 0)
VENT = ((30, 28, 25), .85, 0)
FOOT = ((204, 200, 190), .7, 0)
BUTTON = ((219, 211, 188), .45, 0)
GROMMET = ((176, 172, 160), .6, 0)
CABLE = ((186, 182, 170), .5, 0)
PLATE = ((221, 217, 206), .35, 0)
STEEL = ((204, 204, 198), .35, 0)
SOCKET = ((22, 22, 24), .5, 0)
PAPER = ((204, 203, 196), .35, 0)
PRINT = ((30, 30, 34), .5, 0)
LED = ((96, 16, 14), .15, 0)

COLOR = np.zeros((N, N, 3), np.float32)
COLOR[:] = CASE[0]
RM = np.zeros((N, N, 2), np.float32)
RM[..., 0] = CASE[1] * 255
HEIGHT = np.zeros((N, N), np.float32)  # mm
MPP = np.ones((N, N), np.float32)
FLAT_AO = {}


class Mask:
    @staticmethod
    def of(a, k):
        m = Mask((a.shape[1], a.shape[0]), k)
        m.im = Image.fromarray((a * 255).astype(np.uint8))
        return m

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


def grain(f, amount, size, box=None, tone=.0):
    """Bumps in the height, inside a box in mm or all over."""
    w, h = f.big
    n = RNG.normal(0, 1, (h // SS, w // SS)).astype(np.float32)
    im = Image.fromarray(np.clip(n * 40 + 128, 0, 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(size / f.r.mpp))
    a = np.asarray(im.resize(f.big, Image.BICUBIC), np.float32) - 128
    a = a / max(a.std(), 1e-6)
    m = np.asarray(f.mask().box(*box).im, np.float32) / 255 if box else 1.0
    f.h = Image.fromarray(np.asarray(f.h) + a * amount * m)
    if tone:
        c = np.asarray(f.col, np.float32) * (1 + (a * tone * m)[..., None])
        f.col = Image.fromarray(np.clip(c, 0, 255).astype(np.uint8))


def front():
    f = Face("front")
    X = lambda x: x + L.HW
    grain(f, .008, .3, tone=.003)
    # The badge: a paler plate set a little into the face, with the check mark
    a, b, c, e = L.BADGE
    f.box(X(a) - .2, c - .2, X(b) + .2, e + .2, SHADOW, h=-.3, r=1.2, soft=.1, share=.3)
    f.box(X(a), c, X(b), e, PLATE, r=1.0)
    u, v = X(a), c
    lerp = lambda p, q, t: tuple(p[i] + (q[i] - p[i]) * t for i in range(len(p)))

    def band(lo, hi, stops, n=14):
        """A raised stripe from one end (x0, x1, y) to the other, its colour running through the stops."""
        f.put(f.mask().poly([(u + lo[0], v + lo[2]), (u + lo[1], v + lo[2]), (u + hi[1], v + hi[2]), (u + hi[0], v + hi[2])]), None, h=.25, soft=.08)
        for k in range(n):
            p, q = lerp(lo, hi, k / n), lerp(lo, hi, (k + 1) / n + .02)
            t = (k + .5) / n * (len(stops) - 1)
            col = tuple(round(c) for c in lerp(stops[int(t)], stops[min(int(t) + 1, len(stops) - 1)], t - int(t)))
            f.put(f.mask().poly([(u + p[0], v + p[2]), (u + p[1], v + p[2]), (u + q[1], v + q[2]), (u + q[0], v + q[2])]), (col, .3, 0))

    warm = ((150, 180, 50), (236, 204, 36), (232, 150, 34), (214, 78, 36), (200, 44, 38))
    cool = ((44, 150, 96), (40, 120, 200), (60, 150, 214), (170, 214, 236))
    band((3.9, 4.9, 2.2), (8.3, 9.5, 10.0), warm)
    band((5.1, 6.1, 2.2), (9.9, 11.0, 10.0), warm)
    band((2.5, 3.3, 2.2), (0.9, 1.9, 5.2), cool)
    band((3.4, 4.0, 2.4), (2.3, 3.4, 5.2), cool)
    # The light's window and the button's hole
    a, b, c, e, _ = L.LED
    f.box(X(a), c, X(b), e, DARK)
    a, b, c, e, _ = L.BUTTON_HOLE
    f.box(X(a) - .3, c - .3, X(b) + .3, e + .3, SHADOW, r=.8, share=.5)
    f.done()


def top():
    f = Face("top")
    grain(f, .008, .3, tone=.003)
    f.done()


def side(chart):
    f = Face(chart)
    Yc = (lambda y: L.D - y) if chart == "left" else (lambda y: y)
    grain(f, .008, .3, tone=.003)
    y0, y1 = sorted((Yc(L.BEZEL), Yc(L.D)))
    f.box(y0, L.SEAM - .7, y1, L.SEAM, SHADOW, h=-.5, soft=.12, share=.8)
    f.done()


def back():
    f = Face("back")
    X = lambda x: L.HW - x
    grain(f, .008, .3, tone=.003)
    f.box(0, L.SEAM - .7, L.W, L.SEAM, SHADOW, h=-.5, soft=.12, share=.8)
    # The 23-pin socket in its opening
    b, a, c, e, _ = L.PORT
    a, b = X(a), X(b)
    f.box(a, c, b, e, DARK)
    mx, mz = (a + b) / 2, (c + e) / 2 + .6
    f.box(a + .5, mz - 6.0, b - .5, mz + 6.0, STEEL, h=.3, soft=.1, r=.6)
    for s in (-1, 1):
        f.disc(mx + s * 22.1, mz, 2.4, STEEL, h=.5, soft=.15)
        f.disc(mx + s * 22.1, mz, 1.4, DARK, h=-.6, soft=.1)
    shell = [(mx - 19.2, mz + 4.2), (mx + 19.2, mz + 4.2), (mx + 17.7, mz - 4.2), (mx - 17.7, mz - 4.2)]
    f.put(f.mask().line(shell + shell[:1], 1.6), STEEL, h=.9, soft=.2)
    f.put(f.mask().poly(shell), SOCKET, h=-.4, soft=.1)
    m = f.mask()
    for row, n in ((0, 12), (1, 11)):
        for k in range(n):
            m.disc(mx + (k - (n - 1) / 2) * 2.77, mz + 1.42 - row * 2.84, .6)
    f.put(m, DARK, h=-.3)
    f.done()


def under():
    f = Face("under")
    X = lambda x: L.HW - x
    grain(f, .008, .35, tone=.003)
    m = f.mask()
    for x, y in L.SCREWS:
        for s in (-1, 1):
            m.disc(X(s * x), y, L.SCREW_R)
    f.put(m, SHADOW, h=-2.0, soft=.25)
    m = f.mask()
    for x, y in L.SCREWS:
        for s in (-1, 1):
            m.disc(X(s * x), y, L.SCREW_R - 1.6)
    f.put(m, VENT)
    y, pitch, n, w, length = L.UNDER_VENTS
    m = f.mask()
    for i in range(n):
        x = X((i - (n - 1) / 2) * pitch)
        m.box(x - w / 2, y - length / 2, x + w / 2, y + length / 2, r=.5)
    f.put(m, VENT, h=-1.2, soft=.12)
    # The label, read with the front on the right
    a, b, c, e = L.LABEL
    f.box(X(b), c, X(a), e, PAPER, h=.05, r=1.5, soft=.05)
    lab = Image.new("L", (round((e - c) * f.k), round((b - a) * f.k)), 0)
    lm = Mask(lab.size, f.k)
    put = lambda x, y, t, cap, font=REGULAR, anchor="l": lm.text(x, (b - a) - y, t, cap, font=font, anchor=anchor)
    put(5, 7.5, "AMIGA", 4.4, BOLD_ITALIC)
    put(32, 7.5, "1010", 4.2)
    put(5, 14, "EXTERNAL 3.5 DISK DRIVE", 2.9, BOLD)
    lm.box(4, (b - a) - 17.6, e - c - 4, (b - a) - 17.2)
    put(5, 21, "Power", 2.6)
    put(19, 19.8, "5V     540mA  Power are supplied from", 1.5)
    put(19, 22.6, "12V   420mA  AMIGA1000 personal computer.", 1.5)
    lm.box(4, (b - a) - 25.4, e - c - 4, (b - a) - 25.1)
    put(5, 28.5, "Serial NO.", 2.4)
    put(27, 28.5, "XN0120985", 2.8, MONO)
    lm.box(4, (b - a) - 32.4, e - c - 4, (b - a) - 32.1)
    for k, t in enumerate(("Certified to comply with the limits for a Class B computing device", "pursuant to Subpart J of Part 15 of FCC Rules. See instructions",
                           "if interference to radio reception is suspected.")):
        put(5, 35.5 + k * 2.3, t, 1.2)
    lm.box(4, (b - a) - 49, 40, (b - a) - 44.5, r=.3).box(4.3, (b - a) - 48.7, 39.7, (b - a) - 44.8, r=.2, fill=0)
    put(6, 46.8, "FCC ID: BR96M-1010", 1.3)
    lm.box(4, (b - a) - 55, 40, (b - a) - 50.5, r=.3).box(4.3, (b - a) - 54.7, 39.7, (b - a) - 50.8, r=.2, fill=0)
    put(6, 52.8, "Made in Japan", 1.3)
    full = Image.new("L", f.big, 0)
    turned = lm.im.transpose(Image.ROTATE_270)
    px, py = f.mask().p(X(b), e)
    full.paste(turned, (round(px), round(py)))
    f.put(Mask.of(np.asarray(full, np.float32) / 255, f.k), PRINT)
    f.done()


def main():
    front(), top(), side("left"), side("right"), back(), under()
    for part, mat, ao in (("case", CASE, .9), ("wall", WALL, .78), ("dark", DARK, .5), ("vent", VENT, .55), ("foot", FOOT, .8), ("button", BUTTON, 1),
                          ("grommet", GROMMET, .9), ("cable", CABLE, .95), ("led_drive", LED, 1)):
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
    sv(color, "a1010_basecolor.png")
    sv(orm, "a1010_orm.png")
    sv(nm * .5 + .5, "a1010_normal.png")


main()
