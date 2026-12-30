"""Paint the RQ-2102's textures: python make_textures.py <workdir> (needs pillow and numpy).
Each chart is drawn in the layout's own mm, as layout.spot() lays it out."""

import math
import os
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import layout as L
from atlas import PAD

WORK = sys.argv[1]
N, SS = L.SIZE, 2
RECTS, _ = L.pack()
FONTS = "/usr/share/fonts/liberation/Liberation%s.ttf"
RNG = np.random.default_rng(2102)

# colour, roughness, metal
BLACK = ((12, 12, 13), .46, 0)
DARK = ((7, 7, 7), .9, 0)
PIT = ((12, 12, 12), .8, 0)
SILVER = ((224, 224, 218), .36, 1)
GROOVE = ((40, 40, 40), .5, 1)
HOLE = ((2, 2, 2), .9, 1)
PRINT = ((205, 205, 200), .4, 0)
STRIP = ((192, 192, 188), .34, 1)
BAND = ((10, 10, 10), .3, 1)
LEGEND = ((235, 235, 230), .4, 1)
INK = ((18, 18, 19), .4, 0)
WHITE = ((226, 226, 222), .45, 0)
GREY = ((118, 120, 122), .5, 0)
KEY = ((22, 23, 25), .4, 0)
SYMBOL = ((168, 172, 176), .4, 0)
SMOKE = ((13, 12, 12), .12, 0)
SMOKE_RIB = ((20, 19, 19), .3, 0)
WHEEL = ((34, 34, 35), .5, 0)
RUBBER = ((38, 38, 39), .85, 0)
METAL = ((120, 120, 118), .35, 0)
DIGIT = ((215, 215, 205), .5, 0)

COLOR = np.zeros((N, N, 3), np.float32)
COLOR[:] = BLACK[0]
RM = np.zeros((N, N, 2), np.float32)
RM[..., 0] = BLACK[1]
HEIGHT = np.zeros((N, N), np.float32)  # mm
MPP = np.ones((N, N), np.float32)
AOM = np.ones((N, N), np.float32)  # painted occlusion, times the baked
FLAT_AO = {}


class Face:
    """A chart drawn in the layout's mm: `at` turns layout x, y, z into the chart's two."""

    def __init__(s, chart, mat=BLACK):
        s.chart, s.r = chart, RECTS[chart]
        s.k = SS / s.r.mpp
        s.w, s.h = math.ceil(s.r.P / s.r.mpp) * SS, math.ceil(s.r.Q / s.r.mpp) * SS
        s.c = np.empty((s.h, s.w, 3), np.float32)
        s.c[:] = mat[0]
        s.rm = np.empty((s.h, s.w, 2), np.float32)
        s.rm[:] = mat[1:]
        s.ht = np.zeros((s.h, s.w), np.float32)
        s.ao = np.ones((s.h, s.w), np.float32)

    def mask(s):
        im = Image.new("L", (s.w, s.h), 0)
        return im, ImageDraw.Draw(im)

    def p(s, x, y):
        return x * s.k, s.h - y * s.k

    def put(s, im, mat=None, h=None, soft=0.0, add=True):
        if soft:
            im = im.filter(ImageFilter.GaussianBlur(soft * s.k))
        a = np.asarray(im, np.float32) / 255
        if mat:
            s.c += (np.array(mat[0], np.float32) - s.c) * a[..., None]
            s.rm += (np.array(mat[1:], np.float32) - s.rm) * a[..., None]
        if h is not None:
            s.ht = s.ht + a * h if add else s.ht * (1 - a) + a * h
        return s

    def box(s, x0, y0, x1, y1, mat=None, h=None, r=0, soft=0.0):
        im, d = s.mask()
        (a, b), (c, e) = s.p(x0, y1), s.p(x1, y0)
        d.rounded_rectangle((a, b, c, e), radius=r * s.k, fill=255)
        return s.put(im, mat, h, soft)

    def boxes(s, rects, mat=None, h=None, r=0, soft=0.0):
        im, d = s.mask()
        for x0, y0, x1, y1 in rects:
            (a, b), (c, e) = s.p(x0, y1), s.p(x1, y0)
            d.rounded_rectangle((a, b, c, e), radius=r * s.k, fill=255)
        return s.put(im, mat, h, soft)

    def frame(s, x0, y0, x1, y1, w, mat=None, h=None, r=0, soft=0.0):
        im, d = s.mask()
        (a, b), (c, e) = s.p(x0, y1), s.p(x1, y0)
        d.rounded_rectangle((a, b, c, e), radius=r * s.k, outline=255, width=max(1, round(w * s.k)))
        return s.put(im, mat, h, soft)

    def disc(s, x, y, r, mat=None, h=None, soft=0.0):
        im, d = s.mask()
        a, b = s.p(x, y)
        d.ellipse((a - r * s.k, b - r * s.k, a + r * s.k, b + r * s.k), fill=255)
        return s.put(im, mat, h, soft)

    def poly(s, pts, mat=None, h=None, soft=0.0):
        im, d = s.mask()
        d.polygon([s.p(*q) for q in pts], fill=255)
        return s.put(im, mat, h, soft)

    def text(s, x, y, t, cap, mat, font="Sans-Regular", anchor="m", width=None, turn=0, h=None):
        """Capitals cap mm high with their middle at x, y; squeezed to a width if one is given."""
        f = ImageFont.truetype(FONTS % font, 200)
        b = f.getbbox("H")
        l, _, r, _ = f.getbbox(t)
        k = cap * s.k / (b[3] - b[1])
        tmp = Image.new("L", (r - l + 40, 360), 0)
        ImageDraw.Draw(tmp).text((20 - l, 180 - (b[1] + b[3]) / 2), t, font=f, fill=255)
        w = (r - l + 40) * k if width is None else width * s.k * (r - l + 40) / (r - l)
        tmp = tmp.resize((max(1, round(w)), max(1, round(360 * k))), Image.LANCZOS)
        if turn:
            tmp = tmp.rotate(turn, expand=True)
        px, py = s.p(x, y)
        if anchor == "l" and not turn:
            px += tmp.width / 2 - 20 * tmp.width / (r - l + 40)
        im, _ = s.mask()
        im.paste(255, (round(px - tmp.width / 2), round(py - tmp.height / 2)), tmp)
        return s.put(im, mat, h)

    def grain(s, amount, size=1):
        n = RNG.normal(0, 1, (s.h // SS // size + 1, s.w // SS // size + 1)).astype(np.float32)
        s.ht += np.kron(n, np.ones((SS * size, SS * size), np.float32))[:s.h, :s.w] * amount
        return s

    def done(s):
        def small(a):
            return a.reshape(s.h // SS, SS, s.w // SS, SS, *a.shape[2:]).mean((1, 3))

        r = s.r
        for src, dst in ((s.c, COLOR), (s.rm, RM), (s.ht, HEIGHT), (s.ao, AOM)):
            a = small(src)
            a = np.pad(a, ((PAD, PAD), (PAD, PAD)) + ((0, 0),) * (a.ndim - 2), mode="edge")
            if r.rot:
                a = np.rot90(a, 1)
            dst[r.y:r.y + a.shape[0], r.x:r.x + a.shape[1]] = a
        w, h = r.size()
        MPP[r.y:r.y + h, r.x:r.x + w] = r.mpp


def top():
    f = Face("top")
    f.grain(.02)
    T = lambda x, y: (x + L.HW, y - L.YF)
    a, b, c, d = L.COUNTER
    f.box(*T(a, c), *T(b, d), ((20, 20, 21), .4, 0), h=-.7, r=.8, soft=.12)
    f.text(*T(-12.5, (c + d) / 2), "COUNTER", 2.0, GREY, width=15)
    a, b, c, d = L.DIGITS
    f.box(*T(a - .5, c - .5), *T(b + .5, d + .5), DARK, h=-.6, r=.3, soft=.1)
    for i in range(3):
        x = a + (b - a) * (i + .5) / 3
        f.box(*T(x - 1.4, c), *T(x + 1.4, d), DIGIT)
        f.text(*T(x, (c + d) / 2), "0", 2.6, INK, font="Sans-Bold")
    x, y, w, dd = L.RESET
    f.box(*T(x - w / 2 - .6, y - dd / 2 - .6), *T(x + w / 2 + .6, y + dd / 2 + .6), DARK, h=-.5, r=.4, soft=.1)
    f.box(*T(x - w / 2, y - dd / 2), *T(x + w / 2, y + dd / 2), ((34, 34, 35), .4, 0), h=1.3, r=.5, soft=.15)
    a, b, c, d = L.BADGE
    f.frame(*T(a, c), *T(b, d), .45, WHITE, r=.6)
    f.frame(*T(a + 1, c + 1), *T(b - 1, d - 1), .3, WHITE, r=.3)
    f.text(*T((a + b) / 2, (c + d) / 2), "Slim Line", 2.9, WHITE, width=b - a - 5)
    a, b, c, d = L.MIC
    f.box(*T(a, c), *T(b, d), ((30, 30, 31), .45, 0), h=.5, r=1.2, soft=.15)
    for i in range(3):
        x = a + 3 + i * (b - a - 6) / 2
        f.box(*T(x - .9, c + 2.2), *T(x + .9, d - 2.2), DARK, h=-1.2, r=.5, soft=.1)
    f.text(*T((a + b) / 2, c - 2.6), "MIC", 1.2, GREY)
    f.done()


def strip():
    f = Face("strip", STRIP)
    a, b, c, d = L.STRIP
    w, h = b - a, d - c
    # brushed along its length: fine lines in the colour, the roughness and the height
    n = RNG.normal(0, 1, (f.h, 1)).astype(np.float32)
    f.c *= 1 + .05 * n[..., None]
    f.rm[..., 0] += .05 * n
    f.ht += .012 * n
    f.frame(0, 0, w, h, .9, ((214, 214, 210), .28, 1), h=.35, r=.6, soft=.12)
    f.box(1.5, 1.1, w - 1.5, 7.6, BAND, h=-.15, r=.3, soft=.05)
    f.text(w / 2 + .5, 12.2, "Panasonic", 4.8, BAND, font="Sans-Bold", width=40)
    names = (("RECORD", 12.0), ("PLAY", 7.8), ("REW/REV", 15.0), ("FF/CUE", 11.5), ("STOP/EJECT", 16.5), ("PAUSE", 10.0))
    for i, (t, wd) in enumerate(names):
        x = L.LABELS[i] - a
        if i == 0:
            f.box(x - wd / 2 - 1.3, 2.4, x + wd / 2 + 1.3, 6.3, ((96, 96, 93), .35, 1), r=.4)
            f.frame(x - wd / 2 - 1.3, 2.4, x + wd / 2 + 1.3, 6.3, .35, LEGEND, r=.4)
        f.text(x, 4.35, t, 2.3, LEGEND, width=wd)
    f.done()


def keys():
    f = Face("keys", KEY)
    f.grain(.008)
    d = L.KEY_Y[1] - L.KEY_Y[0]
    for i in range(6):
        x0, x1 = L.key_x(i)
        x0, x1 = x0 - L.KEY_X0, x1 - L.KEY_X0
        x = (x0 + x1) / 2
        y = d * .64
        f.frame(x0, 0, x1, d, .8, ((30, 31, 33), .35, 0), h=-.5, soft=.2)  # the edge falls away
        f.box(x0 + 2.2, y - 5.2, x1 - 2.2, y + 5.2, None, h=-.3, r=1.2, soft=.5)  # the dish under the symbol
        f.box(x - 5.6, 4.4, x + 5.6, 5.6, ((8, 8, 9), .5, 0), h=-.6, r=.5, soft=.1)  # the groove near the front
        f.box(x - 5.6, 5.5, x + 5.6, 5.9, SYMBOL, r=.2)
        tri = lambda cx, s: [(cx - 2.2 * s, y - 2.6), (cx - 2.2 * s, y + 2.6), (cx + 2.3 * s, y)]
        if i == 0:
            f.disc(x, y, 2.5, SYMBOL)
        elif i == 1:
            f.poly([(x - 2.8, y - 3.0), (x - 2.8, y + 3.0), (x + 3.2, y)], SYMBOL)
        elif i == 2:
            f.poly(tri(x - 2.2, -1), SYMBOL), f.poly(tri(x + 2.2, -1), SYMBOL)
        elif i == 3:
            f.poly(tri(x - 2.2, 1), SYMBOL), f.poly(tri(x + 2.2, 1), SYMBOL)
        elif i == 4:
            f.frame(x - 3.2, y - 3.0, x + 3.2, y + 3.0, .5, SYMBOL)
            f.poly([(x - 1.9, y - .4), (x + 1.9, y - .4), (x, y + 1.8)], SYMBOL)
            f.box(x - 1.9, y - 1.7, x + 1.9, y - 1.0, SYMBOL)
        else:
            f.box(x - 2.0, y - 2.6, x - .7, y + 2.6, SYMBOL), f.box(x + .7, y - 2.6, x + 2.0, y + 2.6, SYMBOL)
    f.done()


def grille():
    """Silver all over, with grooves between the slats; inside the speaker's circle the grooves are open, with bridges."""
    f = Face("grille", SILVER)
    x0, x1, y0, y1, up, r = L.GRILLE
    w, h = x1 - x0, y1 - y0
    n = RNG.normal(0, 1, (f.h, 1)).astype(np.float32)
    f.c *= 1 + .025 * n[..., None]
    pitch = h / L.SLATS
    ys = [(i + 1) * pitch for i in range(L.SLATS - 1)]
    g = pitch * .145
    f.boxes([(2.6, y - g, w - 2.6, y + g) for y in ys], GROOVE, h=-1.1, r=g * .9, soft=.14)
    sx, sy, sr = L.SPEAKER
    # the speaker's field: the slats over it are darker, the grooves in it open and black with thin bridges
    im, d = f.mask()
    cx, cy = f.p(sx - x0, sy - y0)
    d.ellipse((cx - sr * f.k, cy - sr * f.k, cx + sr * f.k, cy + sr * f.k), fill=255)
    disc = np.asarray(im.filter(ImageFilter.GaussianBlur(.8 * f.k)), np.float32) / 255
    f.c *= (1 - .13 * disc)[..., None]
    f.ao *= 1 - .2 * disc
    holes = []
    for y in ys:
        half = sr * sr - (y + y0 - sy) ** 2
        if half <= 4:
            continue
        half = half ** .5
        for gx in np.arange(sx - x0 - half, sx - x0 + half - 1.0, 3.5):
            holes.append((max(2.8, gx), y - g * 1.45, min(w - 2.8, gx + 2.9), y + g * 1.45))
    im, d = f.mask()
    for q in holes:
        (a, b), (c, e) = f.p(q[0], q[3]), f.p(q[2], q[1])
        d.rectangle((a, b, c, e), fill=255)
    f.put(im, HOLE, h=-.8, soft=.04)
    f.ao *= 1 - .85 * np.asarray(im, np.float32) / 255
    f.done()


def lid():
    f = Face("lid", SMOKE)
    x0, x1, y0, y1, t, r = L.LID
    T = lambda x, y: (x - x0, y - y0)
    w, h = x1 - x0, y1 - y0
    a, b, c, e = L.RIM
    # ribs all over, then the plain parts over them
    im, d = f.mask()
    for i in range(int(h / .9)):
        yy = f.h - (i * .9 + .25) * f.k
        d.line((0, yy, f.w, yy), fill=255, width=max(1, round(.4 * f.k)))
    f.put(im, SMOKE_RIB, h=.14)
    plain = lambda q, rr: (f.box(*T(q[0], q[2]), *T(q[1], q[3]), SMOKE, r=rr), f.box(*T(q[0], q[2]), *T(q[1], q[3]), None, h=-.14, r=rr))
    plain((a - 1.5, b + 1.5, y0, e + 1.5), 5)  # the rim's field and the band with the lettering under it
    f.ht[:] = np.maximum(f.ht, 0)
    f.frame(*T(a - .8, c - 6), *T(b + .8, e + .8), 1.5, ((30, 29, 28), .18, 0), h=.7, r=5, soft=.2)
    fa, fb, fc, fe = L.FIELD
    f.box(*T(fa, fc), *T(fb, fe), ((7, 7, 7), .2, 0), h=-.35, r=3, soft=.15)
    wa, wb, _, _ = L.WINDOW
    im, d = f.mask()
    for i in range(int((fe - fc) / .9)):
        yy = f.h - (fc - y0 + i * .9 + .45) * f.k
        d.line((f.p(*T(fa + 1, 0))[0], yy, f.p(*T(wa - 1.5, 0))[0], yy), fill=255, width=max(1, round(.4 * f.k)))
        d.line((f.p(*T(wb + 1.5, 0))[0], yy, f.p(*T(fb - 1, 0))[0], yy), fill=255, width=max(1, round(.4 * f.k)))
    f.put(im, ((22, 21, 21), .3, 0), h=.14)
    f.text(*T(1.6, -72.6), "AC/BATTERY\u2022FULL AUTO STOP", 3.0, WHITE, width=76)
    f.box(*T(-61, y0 + .7), *T(61, y0 + 2.3), ((225, 225, 220), .35, 0), h=.15, r=.3)
    f.done()


def well():
    f = Face("well", ((17, 17, 18), .6, 0))
    a, b, c, d, _ = L.WELL
    T = lambda x, y: (x - a, y - c)
    ty = L.TAPE_AT[1]
    f.box(*T(-50, ty - 33), *T(50, ty + 33), ((24, 24, 25), .5, 0), h=.3, r=2, soft=.3)
    for sg in (-1, 1):
        f.disc(*T(sg * 21.25, ty + 2.8), 7.5, ((12, 12, 12), .5, 0), h=-.4, soft=.2)
        f.disc(*T(sg * 21.25, ty + 2.8), 4.2, ((48, 46, 44), .4, 0), h=1.5, soft=.3)
        for k in range(3):
            an = math.radians(90 + 120 * k)
            f.disc(*T(sg * 21.25 + 4.6 * math.cos(an), ty + 2.8 + 4.6 * math.sin(an)), 1.0, ((48, 46, 44), .4, 0), h=1.0, soft=.2)
    f.box(*T(-7, ty - 34), *T(7, ty - 24), METAL, h=2, r=1, soft=.3)
    f.box(*T(-30, ty - 34), *T(-22, ty - 27), ((60, 60, 60), .4, 0), h=1.5, r=1, soft=.3)
    f.disc(*T(27, ty - 27), 5.0, ((22, 22, 22), .8, 0), h=2, soft=.4)
    f.disc(*T(17.5, ty - 25.5), 1.2, ((170, 170, 165), .25, 0), h=2.5, soft=.2)
    f.done()


def seam(f, x0, x1):
    f.box(x0, L.SEAM - .55, x1, L.SEAM + .55, ((3, 3, 3), .9, 0), h=-1.0, soft=.14)


def left():
    f = Face("left")
    f.grain(.02)
    T = lambda y, z: (L.YR - y, z)
    seam(f, 0, L.D)
    y0, y1, z0, z1 = L.PANEL
    f.box(*T(y1, z0), *T(y0, z1), ((13, 13, 14), .5, 0))
    y, z = L.AC
    f.box(*T(y + 10, z - 6), *T(y - 10, z + 6), ((24, 24, 25), .4, 0), h=.8, r=1.5, soft=.15)
    f.box(*T(y + 8.2, z - 3.9), *T(y - 8.2, z + 3.9), DARK, h=-3, r=3.9, soft=.15)
    for dy in (-4.2, 4.2):
        f.disc(*T(y + dy, z), 1.0, ((150, 140, 110), .3, 0), h=1.5, soft=.1)
    f.text(*T(y, z + 8.6), "AC IN ~", 1.3, GREY)
    for (y, z), t in ((L.EAR, "MONITOR"), (L.MICJ, "MIC")):
        f.disc(*T(y, z), 3.0, ((34, 34, 35), .35, 0), h=.5, soft=.12)
        f.disc(*T(y, z), 1.8, DARK, h=-3, soft=.1)
        f.text(*T(y, z + 5.2), t, 1.2, GREY)
    f.disc(*T(*L.REMOTE), 1.1, DARK, h=-2, soft=.1)
    y, z, r, t, out = L.VOLUME
    f.box(*T(y + 12.5, z - t / 2 - .8), *T(y - 12.5, z + t / 2 + .8), DARK, h=-1.5, r=.6, soft=.12)
    f.text(*T(y, z + 12.6), "VOLUME", 1.3, GREY)
    f.text(*T(y + 8, z + 8.2), "MIN", 1.1, GREY)
    f.text(*T(y - 8, z + 8.2), "MAX", 1.1, GREY)
    f.box(*T(y + 4, z + 8.0), *T(y - 4, z + 8.4), GREY)
    f.done()


def plain_side(chart, length):
    f = Face(chart)
    f.grain(.02)
    seam(f, 0, length)
    return f


def front():
    f = plain_side("front", L.W)
    x0, x1, d, z0, z1, w, ln = L.HANDLE
    f.box(x0 + L.HW - .8, z0 - .6, x1 + L.HW + .8, z1 + .6, DARK, h=-1, r=.5, soft=.15)
    f.done()


def under():
    """As it is seen from below with the rear up: the type plate, the caution, the vents, the labels, the battery door."""
    f = Face("under", ((16, 16, 17), .5, 0))
    f.grain(.02)
    T = lambda x, y: (L.HW - x, y - L.YF)
    emb = ((24, 24, 25), .45, 0)
    f.frame(*T(29, 82), *T(-33, 116), .35, emb, h=.3, r=.5, soft=.08)
    f.text(*T(12, 110), "Panasonic", 3.0, emb, font="Sans-Bold", h=.3)
    f.text(*T(9, 105), "Model No. RQ-2102", 1.9, emb, h=.3)
    f.boxes([(*T(25, 87 + i * 3.0), *T(-29, 88.0 + i * 3.0)) for i in range(5)], emb, h=.2, soft=.1)
    f.frame(*T(35, 56), *T(-35, 78), .35, emb, h=.3, r=.5, soft=.08)
    f.text(*T(0, 73.5), "CAUTION", 2.4, emb, font="Sans-Bold", h=.3)
    for x in (27, -27):
        f.poly([T(x - 6, 60), T(x + 6, 60), T(x, 70)], emb, h=.3, soft=.1)
        f.poly([T(x - 4, 61.2), T(x + 4, 61.2), T(x, 67.8)], ((16, 16, 17), .5, 0), h=-.3, soft=.1)
    f.boxes([(*T(17, 59 + i * 2.6), *T(-17, 60.0 + i * 2.6)) for i in range(4)], emb, h=.2, soft=.1)
    a, b, c, d = L.VENT
    f.boxes([(*T(a + j * 2.6 + 1.7, c + i * 2.6), *T(a + j * 2.6, c + i * 2.6 + 1.5)) for i in range(int((d - c) / 2.6)) for j in range(int((b - a) / 2.6))],
            DARK, h=-1.2, soft=.06)
    f.box(*T(57, -30), *T(4, -5), ((20, 20, 21), .35, 0), h=-.4, r=.5, soft=.1)  # a smooth field for a label
    f.box(*T(-12, -24), *T(-48, -13), ((176, 176, 160), .6, 0))  # the paper sticker
    f.text(*T(22, -38), "CAUTION", 1.8, emb, font="Sans-Bold", h=.25)
    f.boxes([(*T(48, -50 + i * 2.4), *T(2, -49.0 + i * 2.4)) for i in range(4)], emb, h=.2, soft=.1)
    for i in range(2):  # how the batteries lie
        for j in range(2):
            f.frame(*T(-18 - j * 13, -50 + i * 6.5), *T(-29 - j * 13, -45 + i * 6.5), .35, emb, h=.3, r=1.2, soft=.08)
    f.disc(*T(-9, 0), 3.4, DARK, h=-2.5, soft=.3)
    f.disc(*T(-9, 0), 1.6, ((90, 90, 86), .4, 0))
    for x in (-58, 58):
        f.disc(*T(x, 106), 3.4, DARK, h=-2.5, soft=.3)
    a, b, c, d = L.BATTERY
    f.frame(*T(b, c), *T(a, d), .6, ((3, 3, 3), .9, 0), h=-.8, r=1.5, soft=.12)
    f.disc(*T(0, d), 12, None, h=-.5, soft=.2)
    f.box(*T(10, c - 1), *T(-10, d - .3), ((16, 16, 17), .5, 0))
    f.box(*T(11, d - 8), *T(-11, d - 3), DARK, h=-1.5, r=.5, soft=.15)
    f.poly([T(-5, d - 11), T(5, d - 11), T(0, d - 14)], emb, h=.3, soft=.1)
    f.text(*T(0, d - 17), "OPEN", 1.6, emb, h=.25)
    for x in (-32, 30):
        f.box(*T(x + 16, c + 7), *T(x - 16, c + 13), DARK, h=-1.0, r=.4, soft=.12)
    f.done()


def main():
    top(), strip(), keys(), grille(), lid(), well(), left(), front(), under()
    plain_side("right", L.D).done(), plain_side("back", L.W).done()
    for part, mat, ao in (("black", BLACK, 1), ("dark", PIT, .45), ("key", KEY, .75), ("smoke", SMOKE, 1), ("wheel", WHEEL, .8), ("rubber", RUBBER, .7), ("print", PRINT, 1)):
        Face(part, mat).done()
        FLAT_AO[part] = ao
    gx = (np.roll(HEIGHT, -1, 1) - np.roll(HEIGHT, 1, 1)) / (2 * MPP)
    gy = (np.roll(HEIGHT, -1, 0) - np.roll(HEIGHT, 1, 0)) / (2 * MPP)
    nm = np.stack([-gx, gy, np.ones_like(HEIGHT)], -1)
    nm /= np.linalg.norm(nm, axis=-1, keepdims=True)
    ao = np.clip(np.load(os.path.join(WORK, "ao.npy"))[::-1], 0, 1).copy()
    FLAT_AO.update(lid=1, keys=1)  # on parts that move: not baked
    for part, v in FLAT_AO.items():
        r = RECTS[part]
        w, h = r.size()
        ao[r.y:r.y + h, r.x:r.x + w] = v
    ao *= AOM
    color = COLOR / 255 * (np.maximum(ao, .02) ** .35)[..., None]
    orm = np.dstack([ao, RM[..., 0], RM[..., 1]])
    out = os.path.join(HERE, "textures")
    sv = lambda a, n: Image.fromarray((np.clip(a, 0, 1) * 255 + .5).astype(np.uint8)).save(os.path.join(out, n), optimize=True)
    sv(color, "rq2102_basecolor.png")
    sv(orm, "rq2102_orm.png")
    sv(nm * .5 + .5, "rq2102_normal.png")


main()
