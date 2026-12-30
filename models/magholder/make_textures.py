"""Paint the magazine holder's textures: python3 make_textures.py
Each chart is drawn as it is seen, in mm from its lower left corner. Needs pillow and numpy."""

import os
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import layout as L
from atlas import PAD

N, SS = L.SIZE, 3
RECTS, _ = L.pack()
RNG = np.random.default_rng(297)
NAME = "magholder"

# colour, roughness, metal
G = round(L.SHELL_GREY * 255)
PLASTIC = ((G, G, G), .35, 0)
HOLLOW = ((34, 34, 36), .8, 0)  # a slot painted on the far shell: the dark inside
PAPER = ((238, 236, 228), .7, 0)
EDGE = ((226, 223, 212), .8, 0)
INK = ((30, 30, 34), .6, 0)
WHITE = ((244, 244, 240), .5, 0)
PRINTS = ((196, 40, 36), (36, 84, 168), (232, 178, 30), (40, 130, 84), (24, 24, 28), (236, 234, 226), (226, 110, 30), (110, 60, 140),
          (30, 150, 170), (150, 30, 70))

COLOR = np.zeros((N, N, 3), np.float32)
COLOR[:] = PLASTIC[0]
RM = np.zeros((N, N, 2), np.float32)
RM[..., 0] = PLASTIC[1] * 255
HEIGHT = np.zeros((N, N), np.float32)  # mm
MPP = np.ones((N, N), np.float32)
AO = np.ones((N, N), np.float32)


class Face:
    def __init__(s, chart, mat=PLASTIC):
        s.r = RECTS[chart]
        w, h = s.r.size()
        s.size = (h - 2 * PAD, w - 2 * PAD) if s.r.rot else (w - 2 * PAD, h - 2 * PAD)
        s.k = SS / s.r.mpp
        s.big = (s.size[0] * SS, s.size[1] * SS)
        s.col = Image.new("RGB", s.big, mat[0])
        s.rm = Image.new("RGB", s.big, (round(mat[1] * 255), round(mat[2] * 255), 0))
        s.h = np.zeros((s.big[1], s.big[0]), np.float32)
        s.ao = np.ones((s.big[1], s.big[0]), np.float32)

    def mask(s):
        return Image.new("L", s.big, 0)

    def p(s, x, y):
        return x * s.k, s.big[1] - y * s.k

    def grid(s):
        """Each texel's place in mm: x to the right, y up."""
        x = (np.arange(s.big[0], dtype=np.float32) + .5) / s.k
        y = (s.big[1] - np.arange(s.big[1], dtype=np.float32) - .5) / s.k
        return np.meshgrid(x, y)

    def put(s, im, mat=None, h=None, soft=0.0, share=1.0, ao=None):
        if mat is not None:
            a = im.point(lambda v: v * share) if share < 1 else im
            s.col.paste(mat[0], (0, 0), a)
            s.rm.paste((round(mat[1] * 255), round(mat[2] * 255), 0), (0, 0), a)
        if h is not None:
            a = im.filter(ImageFilter.GaussianBlur(soft * s.k)) if soft else im
            s.h += np.asarray(a, np.float32) / 255 * h
        if ao is not None:
            a = np.asarray(im, np.float32) / 255
            s.ao = s.ao * (1 - a) + ao * a

    def box(s, x0, y0, x1, y1, mat=None, r=0, **kw):
        m = s.mask()
        (x0, x1), (y0, y1) = sorted((x0, x1)), sorted((y0, y1))
        (a, b), (c, d) = s.p(x0, y1), s.p(x1, y0)
        ImageDraw.Draw(m).rounded_rectangle((a, b, max(c, a + 1), max(d, b + 1)), radius=r * s.k, fill=255)
        s.put(m, mat, **kw)

    def polys(s, polys, mat=None, **kw):
        m = s.mask()
        d = ImageDraw.Draw(m)
        for poly in polys:
            d.polygon([s.p(*c) for c in poly], fill=255)
        s.put(m, mat, **kw)

    def disc(s, x, y, r, mat=None, **kw):
        m = s.mask()
        a, b = s.p(x, y)
        ImageDraw.Draw(m).ellipse((a - r * s.k, b - r * s.k, a + r * s.k, b + r * s.k), fill=255)
        s.put(m, mat, **kw)

    def done(s):
        r = s.r
        for src, dst in ((s.col, COLOR), (s.rm, RM), (Image.fromarray(s.h), HEIGHT), (Image.fromarray(s.ao), AO)):
            im = src.resize(s.size, Image.BOX)
            if r.rot:
                im = im.transpose(Image.ROTATE_90)
            a = np.asarray(im, np.float32)
            a = a[..., :dst.shape[2]] if dst.ndim == 3 else a
            a = np.pad(a, ((PAD, PAD), (PAD, PAD)) + ((0, 0),) * (a.ndim - 2), mode="edge")
            dst[r.y:r.y + a.shape[0], r.x:r.x + a.shape[1]] = a
            MPP[r.y:r.y + a.shape[0], r.x:r.x + a.shape[1]] = r.mpp


def inside(f, top, wide):
    """Painted occlusion of the holder's inside: darker towards the floor and into the upright corners."""
    x, z = f.grid()
    depth = np.clip((top(x) - z) / 120, 0, 1)  # how far under the wall's top
    corner = np.exp(-np.minimum(x, wide - x) / 14)
    f.ao = np.clip(1 - .3 * depth - .22 * np.exp(-z / 22) - .16 * corner * depth, .3, 1).astype(np.float32)


def slots(panel):
    return [[(u0, v0), (u1, v0), (u1, tr), (u0, tl)] for u0, u1, v0, tl, tr in panel[1]]


def shell():
    side_top = np.vectorize(L.side_top)
    f = Face("in_side")
    inside(f, side_top, L.D)
    f.done()
    for name, top, wide in (("in_low", lambda x: L.LOW, L.W), ("in_tall", lambda x: L.H, L.W)):
        f = Face(name)
        inside(f, top, wide)
        f.done()
    f = Face("floor")
    x, y = f.grid()
    edge = np.minimum(np.minimum(x, L.W - x), np.minimum(y, L.D - y))
    f.ao = (.55 - .2 * np.exp(-edge / 12) + .2 * np.clip((y - 60) / 185, 0, 1)).astype(np.float32)  # lighter at the low end
    f.done()
    # The far shell: the slots are paint
    for name, panel in (("side", L.side_panel()), ("low", L.low_panel())):
        f = Face(name)
        f.polys(slots(panel), HOLLOW, h=-1.2, soft=.25, ao=.45)
        f.done()
    f = Face("tall")
    f.disc(L.HOLE[0] + L.HW, L.HOLE[1], L.HOLE[2], HOLLOW, h=-1.2, soft=.25, ao=.45)
    f.done()
    for name, panel, top, wide in (("far_in_side", L.side_panel(), side_top, L.D), ("far_in_low", L.low_panel(), lambda x: L.LOW, L.W)):
        f = Face(name)
        inside(f, top, wide)
        ao = f.ao
        f.polys(slots(panel), HOLLOW, ao=.45)
        f.ao = np.minimum(f.ao, ao)
        f.done()
    Face("plastic").done()
    f = Face("reveal")
    f.ao[:] = .78
    f.done()


def words(f, x, y, w, h, mat, n=3):
    """Lettering too small to read: blocks along a line."""
    for _ in range(n):
        d = float(RNG.uniform(.2, .45)) * w
        if d > w:
            break
        f.box(x, y, x + d, y + h, mat, r=h * .2)
        x, w = x + d + h * .6, w - d - h * .6


def magazines():
    w, h, t = L.MAG
    for v in range(L.COVERS):
        ground, band, ink = PRINTS[(v * 3 + 1) % len(PRINTS)], PRINTS[(v * 3 + 4) % len(PRINTS)], WHITE if v != 2 else INK
        f = Face(f"cover{v}", (ground, .4, 0))
        f.box(0, h - 62, w, h, (band, .4, 0))  # the masthead
        words(f, 14, h - 50, w - 28, 30, ink, 1)
        f.box(14, 70, w - 14, h - 78, (PRINTS[(v * 5 + 2) % len(PRINTS)], .4, 0))  # the picture
        f.box(30, 110, w - 60, h - 130, (PRINTS[(v * 7 + 5) % len(PRINTS)], .4, 0), share=.7)
        for q in (48, 34, 20):
            words(f, 14, q, w - 28, 8, ink)
        x, y = f.grid()
        f.ao = np.clip(.5 + y / h * .5, 0, 1).astype(np.float32)  # down between the others, and in the holder
        f.done()
    for i in range(L.CAPACITY):
        ground = PRINTS[(i * 7 + 3) % len(PRINTS)]
        light = sum(ground) > 450
        f = Face(f"spine{i}", (ground, .45, 0))
        if i % 3 == 0:
            f.box(0, h - 40, t, h - 12, (PRINTS[(i * 3 + 5) % len(PRINTS)], .45, 0))
        y = h - 55 - float(RNG.uniform(0, 30))
        for _ in range(int(RNG.integers(2, 5))):
            d = float(RNG.uniform(18, 60))
            f.box(1.2, y - d, t - 1.2, y, INK if light else WHITE, r=.4)
            y -= d + float(RNG.uniform(6, 16))
        f.box(1.0, 10, t - 1.0, 22, INK if light else WHITE, share=.7)
        f.ao[:] = .92
        f.done()
    f = Face("pages", PAPER)
    for x in np.arange(.5, t, .9):
        f.box(x, 0, x + .25, h, EDGE, share=.8)
    f.box(0, 0, .35, h, (PRINTS[4], .5, 0), share=.5)
    f.box(t - .35, 0, t, h, (PRINTS[4], .5, 0), share=.5)
    f.done()


def label():
    """The placeholder that the label's own material has in the file."""
    x0, x1, z0, z1 = L.LABEL
    k = 4
    w, h = int((x1 - x0) * k), int((z1 - z0) * k)
    im = Image.new("RGB", (w, h), PAPER[0])
    d = ImageDraw.Draw(im)
    d.rectangle((0, 0, w - 1, h - 1), outline=(120, 120, 120), width=3)
    d.rectangle((0, 0, w - 1, 28 * k), fill=(36, 84, 168))
    d.rounded_rectangle((8 * k, 9 * k, 34 * k, 19 * k), radius=k, fill=WHITE[0])
    for y in range(40 * k, h - 10 * k, 14 * k):
        d.line((6 * k, y, w - 6 * k, y), fill=(150, 160, 185), width=2)
    for y, n in ((40, 22), (54, 30), (68, 16)):
        d.rounded_rectangle((8 * k, (y - 8) * k, (8 + n) * k, (y - 2) * k), radius=k, fill=(50, 50, 70))
    return im.resize((256, 768), Image.LANCZOS)


def main():
    shell(), magazines()
    gx = (np.roll(HEIGHT, -1, 1) - np.roll(HEIGHT, 1, 1)) / (2 * MPP)
    gy = (np.roll(HEIGHT, -1, 0) - np.roll(HEIGHT, 1, 0)) / (2 * MPP)
    nm = np.stack([-gx, gy, np.ones_like(HEIGHT)], -1)
    half = lambda a: a.reshape(N // 2, 2, N // 2, 2, *a.shape[2:]).mean((1, 3))
    nm = half(nm / np.linalg.norm(nm, axis=-1, keepdims=True))
    nm /= np.linalg.norm(nm, axis=-1, keepdims=True)
    color = COLOR / 255 * (np.maximum(AO, .02) ** .35)[..., None]
    orm = np.dstack([half(AO), half(RM[..., 0]) / 255, half(RM[..., 1]) / 255])
    out = os.path.join(HERE, "textures")
    os.makedirs(out, exist_ok=True)
    sv = lambda a, n: Image.fromarray((np.clip(a, 0, 1) * 255 + .5).astype(np.uint8)).save(os.path.join(out, n), optimize=True)
    sv(color, NAME + "_basecolor.png")
    sv(orm, NAME + "_orm.png")
    sv(nm * .5 + .5, NAME + "_normal.png")
    label().save(os.path.join(out, NAME + "_label.png"), optimize=True)


main()
