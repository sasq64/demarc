"""Paint the disk box's textures: python3 make_textures.py <workdir>
Each chart is drawn as it is seen, in mm from its lower left corner."""

import os
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import layout as L
from atlas import PAD

WORK = sys.argv[1]
N, SS = L.SIZE, 2
RECTS, _ = L.pack()
RNG = np.random.default_rng(35)
NAME = "diskbox35"

# colour, roughness, metal
CASE = ((203, 196, 178), .5, 0)
UNDER = ((188, 181, 163), .6, 0)
SHADOW = ((70, 66, 58), .8, 0)
DARK = ((30, 29, 27), .8, 0)
SMOKE = ((38, 34, 31), .25, 0)
METAL = ((186, 186, 182), .32, 1)
STEEL = ((150, 150, 147), .4, 1)
PAPER = ((236, 232, 220), .6, 0)
RULE = ((150, 160, 185), .6, 0)
SHUTTER = ((176, 178, 180), .35, 0)
PRINTS = ((200, 45, 40), (45, 85, 180), (50, 140, 75), (130, 70, 150), (235, 140, 30))

COLOR = np.zeros((N, N, 3), np.float32)
COLOR[:] = CASE[0]
RM = np.zeros((N, N, 2), np.float32)
RM[..., 0] = CASE[1] * 255
HEIGHT = np.zeros((N, N), np.float32)  # mm
MPP = np.ones((N, N), np.float32)
OWN_AO = {}  # charts that are not baked: their occlusion


def plastic(i):
    """A disk's colour as minimarc makes it: the plastic's times the shell's grey, both linear."""
    lin = lambda c: ((c + .055) / 1.055) ** 2.4 if c > .04045 else c / 12.92
    srgb = lambda c: 1.055 * c ** (1 / 2.4) - .055 if c > .0031308 else c * 12.92
    return tuple(round(255 * srgb(lin(c / 255) * lin(L.SHELL_GREY))) for c in L.PLASTICS[i]), .45, 0


class Face:
    def __init__(s, chart, mat=CASE):
        s.r = RECTS[chart]
        w, h = s.r.size()
        s.size = (h - 2 * PAD, w - 2 * PAD) if s.r.rot else (w - 2 * PAD, h - 2 * PAD)
        s.k = SS / s.r.mpp
        s.big = (s.size[0] * SS, s.size[1] * SS)
        s.col = Image.new("RGB", s.big, mat[0])
        s.rm = Image.new("RGB", s.big, (round(mat[1] * 255), round(mat[2] * 255), 0))
        s.h = np.zeros((s.big[1], s.big[0]), np.float32)

    def mask(s):
        return Image.new("L", s.big, 0)

    def p(s, x, y):
        return x * s.k, s.big[1] - y * s.k

    def put(s, im, mat=None, h=None, soft=0.0, share=1.0):
        if mat is not None:
            a = im.point(lambda v: v * share) if share < 1 else im
            s.col.paste(mat[0], (0, 0), a)
            s.rm.paste((round(mat[1] * 255), round(mat[2] * 255), 0), (0, 0), a)
        if h is not None:
            a = im.filter(ImageFilter.GaussianBlur(soft * s.k)) if soft else im
            s.h += np.asarray(a, np.float32) / 255 * h

    def box(s, x0, y0, x1, y1, mat=None, h=None, r=0, soft=0.0, share=1.0):
        m = s.mask()
        (x0, x1), (y0, y1) = sorted((x0, x1)), sorted((y0, y1))
        (a, b), (c, d) = s.p(x0, y1), s.p(x1, y0)
        ImageDraw.Draw(m).rounded_rectangle((a, b, max(c, a + 1), max(d, b + 1)), radius=r * s.k, fill=255)
        s.put(m, mat, h, soft, share)

    def disc(s, x, y, r, mat=None, h=None, soft=0.0, share=1.0):
        m = s.mask()
        a, b = s.p(x, y)
        ImageDraw.Draw(m).ellipse((a - r * s.k, b - r * s.k, a + r * s.k, b + r * s.k), fill=255)
        s.put(m, mat, h, soft, share)

    def grain(s, amount, size=.3, tone=.012):
        w, h = s.big
        n = RNG.normal(0, 1, (h // SS + 1, w // SS + 1)).astype(np.float32)
        im = Image.fromarray(np.clip(n * 40 + 128, 0, 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(size / s.r.mpp))
        a = np.asarray(im.resize(s.big, Image.BICUBIC), np.float32) - 128
        s.h += a / max(a.std(), 1e-6) * amount
        low = Image.fromarray(RNG.integers(0, 255, (max(2, h // 90), max(2, w // 90)), np.uint8)).resize(s.big, Image.BICUBIC)
        c = np.asarray(s.col, np.float32) * (1 + (np.asarray(low, np.float32)[..., None] / 255 - .5) * 2 * tone)
        s.col = Image.fromarray(np.clip(c, 0, 255).astype(np.uint8))

    def shade(s, lo, hi):
        """Darker towards the bottom of the chart: from `hi` of the colour at the top to `lo`."""
        g = np.linspace(hi, lo, s.big[1], dtype=np.float32)[:, None, None]
        s.col = Image.fromarray(np.clip(np.asarray(s.col, np.float32) * g, 0, 255).astype(np.uint8))

    def done(s, ao=None):
        r = s.r
        for src, dst in ((s.col, COLOR), (s.rm, RM), (Image.fromarray(s.h), HEIGHT)):
            im = src.resize(s.size, Image.BOX)
            if r.rot:
                im = im.transpose(Image.ROTATE_90)
            a = np.asarray(im, np.float32)
            a = a[..., :dst.shape[2]] if dst.ndim == 3 else a
            a = np.pad(a, ((PAD, PAD), (PAD, PAD)) + ((0, 0),) * (a.ndim - 2), mode="edge")
            dst[r.y:r.y + a.shape[0], r.x:r.x + a.shape[1]] = a
            MPP[r.y:r.y + a.shape[0], r.x:r.x + a.shape[1]] = r.mpp
        if ao is not None:
            OWN_AO[r] = ao


def walls():
    for name in ("out_front", "out_back", "out_left", "out_right", "in_front", "in_back"):
        f = Face(name)
        f.grain(.015)
        f.done()
    # The slots that dividers stand in, up the inside of the long walls and across the floor
    slots = [y for y in np.arange(-L.HD + 16, L.HD - 6, 8.0)]
    for name, sign in (("in_left", 1), ("in_right", -1)):
        f = Face(name)
        f.grain(.015)
        for y in slots:
            p = (y + L.HD) if sign > 0 else (L.HD - y)
            top = L.rim(y) + L.LIP - 5
            f.box(p - 1.6, L.FLOOR - 2, p - .9, top, h=.6, soft=.12)
            f.box(p + .9, L.FLOOR - 2, p + 1.6, top, h=.6, soft=.12)
            f.box(p - .9, L.FLOOR - 2, p + .9, top, SHADOW, share=.14)
        f.done()
    f = Face("floor")
    f.grain(.015)
    for y in slots:
        q = y + L.HD
        f.box(6, q - 1.6, L.W - 6, q - .9, h=.6, soft=.12)
        f.box(6, q + .9, L.W - 6, q + 1.6, h=.6, soft=.12)
        f.box(6, q - .9, L.W - 6, q + .9, SHADOW, share=.14)
    f.done()
    f = Face("under", UNDER)
    f.grain(.015)
    f.done()
    Face("rim").done()


def lock():
    f = Face("lock", METAL)
    c, r = L.LOCK_CHART / 2, L.LOCK_R
    f.box(0, 0, 2 * c, 2 * c, STEEL)
    f.disc(c, c, r - .8, METAL, h=.3, soft=.15)
    f.disc(c, c, r - 2.4, STEEL, h=-.25, soft=.1)
    f.disc(c, c, r - 2.8, METAL, h=.25, soft=.1)
    f.box(c - .55, c - 2.9, c + .55, c + 2.9, DARK, h=-1.2, soft=.05)
    f.box(c - 1.1, c - .5, c + 1.1, c + .5, DARK, h=-1.2, soft=.05)
    f.done(1.0)


def disks():
    """A 3.5" disk's front as models/media draws it, x to the right and the shutter's end up, in each plastic."""
    hx, hy = L.DISK[0] / 2, L.DISK[1] / 2
    for v in range(L.VARIANTS):
        shell = plastic(v)
        f = Face(f"disk{v}", shell)
        X, Y = lambda x: x + hx, lambda y: y + hy
        f.box(X(-36.1), Y(-hy) - 1, X(35.5), Y(10.3), h=-.3, soft=.1)
        f.box(X(-35.3), Y(-45.5), X(34.7), Y(8.5), PAPER, r=1.0)
        ink = (PRINTS[v], .6, 0)
        if v % 2:
            f.box(X(-35.3), Y(-1.0), X(34.7), Y(8.5), ink, r=1.0)
            rules = [Y(y) for y in (-10, -19, -28, -37)]
        else:
            f.box(X(-35.3), Y(-45.5), X(-23.3), Y(8.5), ink, r=1.0)
            rules = [Y(y) for y in (-4, -14, -24, -34)]
        for q in rules:
            f.box(X(-31 if v % 2 else -19), q - .2, X(31), q + .2, RULE)
        # Handwriting, far too small to read
        for q, n in zip(rules[:3], (5, 3, 2)):
            x = -29.0 if v % 2 else -17.0
            for _ in range(n):
                w = float(RNG.uniform(4, 9))
                f.box(X(x), q + .9, X(x + w), q + 2.5, ((40, 40, 60), .6, 0), r=.8, share=.3)
                x += w + 2.0
        f.box(X(-35.7), Y(16.7), X(23.6), Y(hy), h=-.2, soft=.08)
        f.box(X(-23.2), Y(17.1), X(23.6), Y(hy), SHUTTER, h=.15)
        f.box(X(4.6), Y(19.0), X(16.2), Y(42.7), DARK, h=-.6)
        f.shade(1.0, .8)  # the low end is down in the box, between the others
        f.done(1.0)
    shell = plastic(L.variant(0))
    f = Face("disk_back", shell)
    X, Y = lambda x: hx - x, lambda y: y + hy
    f.box(X(23.6), Y(17.1), X(-23.2), Y(hy), SHUTTER, h=.15)
    f.box(X(16.2), Y(19.0), X(4.6), Y(42.7), DARK, h=-.6)
    f.disc(X(0), Y(.8), 13.2, DARK, h=-.3, share=.6)
    f.disc(X(0), Y(.8), 12.25, SHUTTER)
    f.box(X(36.3), Y(-45.5), X(-36.0), Y(-32.0), h=-.2, soft=.08)
    f.shade(1.0, .8)
    f.done(1.0)


def label():
    """The placeholder that the label's own material has in the file."""
    k = 8
    w, h = int(L.LABEL[0] * k), int(L.LABEL[1] * k)
    im = Image.new("RGB", (w, h), PAPER[0])
    d = ImageDraw.Draw(im)
    d.rectangle((0, 0, w - 1, 10 * k), fill=(36, 84, 168))
    d.rounded_rectangle((4 * k, 3 * k, 26 * k, 7 * k), radius=k, fill=(240, 240, 236))
    for y, n in ((19, 38), (27, 26), (35, 0)):
        d.line((4 * k, y * k, w - 4 * k, y * k), fill=RULE[0], width=2)
        if n:
            d.rounded_rectangle((5 * k, (y - 5) * k, (5 + n) * k, (y - 1) * k), radius=k, fill=(50, 50, 70))
    d.rectangle((0, 0, w - 1, h - 1), outline=(120, 120, 120), width=3)
    return im.resize((512, 256), Image.LANCZOS)


def main():
    walls(), lock(), disks()
    flats = [("plastic", CASE, .8), ("smoke", SMOKE, .9), ("metal", METAL, .9), ("dark", SHADOW, .7)]
    flats += [(f"edge{v}", plastic(v), .92) for v in range(L.VARIANTS)]
    for part, mat, ao in flats:
        Face(part, mat).done(ao)
    gx = (np.roll(HEIGHT, -1, 1) - np.roll(HEIGHT, 1, 1)) / (2 * MPP)
    gy = (np.roll(HEIGHT, -1, 0) - np.roll(HEIGHT, 1, 0)) / (2 * MPP)
    nm = np.stack([-gx, gy, np.ones_like(HEIGHT)], -1)
    half = lambda a: a.reshape(N // 2, 2, N // 2, 2, *a.shape[2:]).mean((1, 3))
    nm = half(nm / np.linalg.norm(nm, axis=-1, keepdims=True))
    nm /= np.linalg.norm(nm, axis=-1, keepdims=True)
    ao = np.clip(np.load(os.path.join(WORK, "ao.npy"))[::-1], 0, 1).copy()
    for r, v in OWN_AO.items():
        w, h = r.size()
        ao[r.y // 2:(r.y + h + 1) // 2, r.x // 2:(r.x + w + 1) // 2] = v
    big = ao.repeat(2, 0).repeat(2, 1)
    color = COLOR / 255 * (np.maximum(big, .02) ** .35)[..., None]
    orm = np.dstack([ao, half(RM[..., 0]) / 255, half(RM[..., 1]) / 255])
    out = os.path.join(HERE, "textures")
    os.makedirs(out, exist_ok=True)
    sv = lambda a, n: Image.fromarray((np.clip(a, 0, 1) * 255 + .5).astype(np.uint8)).save(os.path.join(out, n), optimize=True)
    sv(color, NAME + "_basecolor.png")
    sv(orm, NAME + "_orm.png")
    sv(nm * .5 + .5, NAME + "_normal.png")
    label().save(os.path.join(out, NAME + "_label.png"), optimize=True)


main()
