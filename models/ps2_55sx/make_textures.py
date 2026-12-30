"""Paint the PS/2 Model 55 SX's textures: python3 make_textures.py <workdir>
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
RNG = np.random.default_rng(8555)

# colour, roughness, metal
PLASTIC = ((224, 221, 210), .62, 0)
STEEL = ((227, 225, 216), .5, 0)  # the cover's paint
CASE = PLASTIC
GREY = ((118, 109, 98), .6, 0)
GREY_DARK = ((84, 80, 75), .6, 0)
SEAM = ((120, 116, 106), .7, 0)
METAL = ((186, 186, 182), .34, 1)
METAL_DARK = ((70, 70, 70), .4, 1)
PIN = ((200, 180, 110), .3, 1)
BLACK = ((25, 25, 26), .5, 0)
DARK = ((5, 5, 5), .9, 0)
RUBBER = ((34, 34, 35), .85, 0)
WHITE = ((238, 237, 230), .45, 0)
BLUE = ((38, 112, 178), .45, 0)
BADGE = ((150, 150, 147), .36, 0)
BADGE_INK = ((70, 70, 72), .4, 0)
INK = ((120, 118, 112), .5, 0)
PRINT = ((225, 225, 220), .5, 0)
PAPER = ((230, 230, 224), .5, 0)
LED_POWER = ((30, 110, 40), .15, 0)
LED_DISK = ((110, 78, 22), .15, 0)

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




def turned(m, x, y, deg):
    """The stencil turned about a point in mm."""
    out = Mask(m.im.size, m.k)
    out.im = m.im.rotate(deg, resample=Image.BICUBIC, center=m.p(x, y))
    return out


def striped(m, x0, x1, y0, y1, bars):
    """Cut a wordmark into bars, as IBM's."""
    pitch = (y1 - y0) / (bars - .4)
    for i in range(bars - 1):
        y = y0 + pitch * (i + .6)
        m.box(x0, y, x1, y + pitch * .4, fill=0)
    return m


def front():
    f = Face("front", PLASTIC)
    fx = lambda x: x + L.HW
    f.grain(.012)
    r0, r1, r2 = L.ROW
    # The recessed row's parts meet under the panels' gaps; the gaps are dark at their floor
    for x in L.PANEL_X[1:-1]:
        f.box(fx(x) - .35, r0, fx(x) + .35, r1, SEAM, -.4, soft=.2)
    f.box(fx(L.PANEL_X[0]) - .5, r0 - .3, fx(L.PANEL_X[4]) + .5, r0 + .5, SEAM, share=.5)
    x0, x1, z0, z1, n, w = L.VENTS
    m = f.mask()
    for i in range(n):
        x = x0 + (x1 - x0 - w) * i / (n - 1)
        m.box(fx(x), z0, fx(x) + w, z1, r=w / 2)
    f.put(m, DARK, -2.0, soft=.25)
    x, z, r = L.HDD_DOT
    f.disc(fx(x), z, r, ((92, 70, 30), .2, 0), -.2)
    for box in (L.LED_POWER, L.LED_DISK):
        a, b, c, e = box
        f.box(fx(a) - .5, c - .5, fx(b) + .5, e + .5, BLACK, -.3, r=.3)
    # The badge: an oval plate with the wordmark and two lines, set at a slant
    bx, bz, hw, hh, deg = L.BADGE
    m = f.mask()
    m.d.ellipse((*m.p(fx(bx) - hw, bz + hh), *m.p(fx(bx) + hw, bz - hh)), fill=255)
    f.put(m, BADGE, .5, soft=.25)
    m = f.mask().text(fx(bx) - 1.5, bz + 3.3, "IBM", 6.0, font="Serif-Bold", width=17.0, bold=.25)
    striped(m, fx(bx) - hw, fx(bx) + hw, bz + .3, bz + 6.3, 8)
    m.text(fx(bx) + .5, bz - 2.6, "Personal System/2", 1.9, font="Sans-Italic", width=20.0)
    m.text(fx(bx) + 1.5, bz - 5.8, "Model 55 SX", 1.9, font="Sans-Italic", width=14.0)
    f.put(turned(m, fx(bx), bz, deg), BADGE_INK)
    # The switch's marks, and the type label
    x, za, zb = L.MARKS
    m = f.mask().box(fx(x) - .3, za - 3, fx(x) + .3, za + 3)
    m.disc(fx(x), zb, 2.6).disc(fx(x), zb, 2.0, fill=0)
    f.put(m, INK, -.15)
    a, b, c, e = L.TYPE_LABEL
    f.box(fx(a), c, fx(b), e, PAPER, .05)
    f.text(fx((a + b) / 2), (c + e) / 2 + .9, "TYPE 8555-041", 1.1, PRINT_DARK, font="Sans-Bold")
    f.text(fx((a + b) / 2), (c + e) / 2 - .9, "S/N 55-0000000", 1.1, PRINT_DARK)
    # The drive: the slot's lip and the hollow for a thumb
    a, b, c, e = L.SLOT[:4]
    f.box(fx(a) - .6, c - .6, fx(b) + .6, e + .6, None, -.3, r=.5, soft=.3)
    f.done()


def top():
    f = Face("top", STEEL)
    f.grain(.006, size=.5)
    f.box(0, 0, L.W, L.BEZEL_D, PLASTIC)
    f.box(0, L.BEZEL_D - .4, L.W, L.BEZEL_D + .4, SEAM, -.5, soft=.25)
    f.done()


def side(chart):
    f = Face(chart, STEEL)
    f.grain(.006, size=.5)
    fy = (lambda y: L.D - y) if chart == "left" else (lambda y: y)
    a, b = sorted((fy(0), fy(L.BEZEL_D)))
    f.box(a, 0, b, L.H, PLASTIC)
    f.box(fy(L.BEZEL_D) - .4, 0, fy(L.BEZEL_D) + .4, L.H, SEAM, -.5, soft=.25)
    if chart == "left":
        v = L.SIDE_VENTS
        m = f.mask()
        for y0, y1 in v["y"]:
            n = int((y1 - y0) / v["pitch"])
            for i in range(n + 1):
                y = fy(y0 + i * v["pitch"])
                for z0, z1 in v["z"]:
                    m.box(y - v["width"] / 2, z0, y + v["width"] / 2, z1, r=v["width"] / 2)
        f.put(m, DARK, -1.2, soft=.2)
        y, z, r = L.LOCK
        f.disc(fy(y), z, r, METAL_DARK[:2] + (0,), .6, soft=.3)
        f.disc(fy(y), z, r * .55, ((150, 150, 146), .35, 0), -.3, soft=.2)
        f.box(fy(y) - .4, z - 2, fy(y) + .4, z + 2, BLACK)
    f.done()


def dsub(f, x, z, hw, pins, male):
    h = L.DSUB_H
    f.box(x - hw + 1.6, z - h + 1.2, x + hw - 1.6, z + h - 1.2, (BLACK if not male else METAL_DARK), -1.5 if male else -.2, r=1.2)
    m = f.mask()
    rows = (pins // 2 + 1, pins // 2) if pins != 15 else (5, 5, 5)
    for k, n in enumerate(rows):
        zz = z + (len(rows) - 1) * .5 * 2.4 / (len(rows) - 1) * 1.0 - k * 2.4 * (1 if len(rows) == 2 else .8) + (0 if len(rows) == 2 else -.3)
        span = (hw - 4.2) * 2 * (n - 1) / (rows[0] - 1)
        for i in range(n):
            m.disc(x - span / 2 + span * i / max(1, n - 1), zz, .45)
    f.put(m, PIN if male else DARK, .3 if male else -.5)


def back():
    f = Face("back", GREY)
    f.grain(.01)
    a, b, c, e, _ = L.VOLT
    f.box(a, c, b, e, BLACK)
    f.box(a + 9, c + 4, b - 9, e - 4, ((150, 30, 28), .5, 0), .8, r=.5, soft=.2)
    f.text((a + b) / 2, (c + e) / 2, "115", 2.2, PRINT, font="Sans-Bold")
    a, b, c, e, _ = L.INLET
    f.box(a, c, b, e, BLACK)
    f.box(a + 4, c + 2.5, b - 4, e - 2.5, DARK, -3, r=2, soft=.5)
    for dx, dz in ((-7, -1.5), (7, -1.5), (0, 2.5)):
        f.box((a + b) / 2 + dx - 1, (c + e) / 2 + dz - 2, (a + b) / 2 + dx + 1, (c + e) / 2 + dz + 2, METAL)
    # The fan behind its guard
    x, z, r, _ = L.FAN
    f.disc(x, z, r + 1, DARK)
    f.disc(x, z, r - 3, ((16, 16, 17), .5, 0))
    m = f.mask()
    for k in range(7):
        t = math.radians(360 * k / 7)
        m.poly([(x + 13 * math.cos(t), z + 13 * math.sin(t)), (x + (r - 4) * math.cos(t + .25), z + (r - 4) * math.sin(t + .25)),
                (x + (r - 4) * math.cos(t + .8), z + (r - 4) * math.sin(t + .8)), (x + 13 * math.cos(t + .6), z + 13 * math.sin(t + .6))])
    f.put(m, ((38, 38, 40), .4, 0), .8, soft=.6)
    # The moulded logo
    x, z, hw, hh = L.REAR_LOGO
    m = f.mask()
    m.d.ellipse((*m.p(x - hw, z + hh), *m.p(x + hw, z - hh)), fill=255)
    f.put(m, None, -.35, soft=.2)
    m = striped(f.mask().text(x, z, "IBM", 6.0, font="Serif-Bold", width=17.0, bold=.25), x - hw, x + hw, z - 3.1, z + 3.1, 8)
    f.put(turned(m, x, z, 20), None, .45, soft=.12)
    # The rating label
    a, b, c, e = L.REAR_LABEL
    f.box(a, c, b, e, BLACK, .05)
    m = f.mask()
    for i, (u0, u1) in enumerate(((0, .98), (0, .7), (.02, .32), (.02, .32), (0, .15), (0, .15))):
        zz = e - 1.6 - i * (2.2 if i < 2 else 3.2)
        m.box(a + 2 + (b - a - 4) * u0, zz - .45, a + 2 + (b - a - 4) * u1, zz + .45)
    for i in range(5):
        m.disc(a + 30 + i * 10.5, c + 6, 2.6).disc(a + 30 + i * 10.5, c + 6, 2.0, fill=0)
    for i in range(2):
        m.box(a + 36 + i * 24, c + 12.5, a + 52 + i * 24, c + 13.3).box(a + 36 + i * 24, c + 14.6, a + 50 + i * 24, c + 15.4)
    f.put(m, PRINT)
    # The card slots: three covers, the screws at their left
    a, b, c, e, _ = L.SLOTS
    f.box(a, c, b, e, GREY_DARK)
    pitch = (e - c) / L.SLOT_N
    for i in range(L.SLOT_N):
        z0 = c + pitch * i
        f.box(a + 9, z0 + 1.2, b - 1.5, z0 + pitch - 1.2, ((98, 93, 87), .55, 0), .8, soft=.2)
        f.box(a + 9, z0 + pitch - 1.2, b - 1.5, z0 + pitch, DARK)
        f.disc(a + 4.5, z0 + pitch * .55, 3.0, ((60, 58, 56), .4, 0), 1.0, soft=.4)
        f.box(a + 2.2, z0 + pitch * .55 - .35, a + 6.8, z0 + pitch * .55 + .35, DARK, -.5)
        f.text(b + 6.5, z0 + pitch / 2, str(i + 1), 3.0, ((150, 145, 138), .5, 0))
    a, b, c, e, _ = L.KBD
    f.box(a, c, b, e, GREY_DARK)
    for i in range(2):
        f.disc(a + 10 + i * 19, (c + e) / 2, 4.6, GREY, .6, soft=.3)
    # The bare plate: what is printed on it stays metal
    a, b, c, e, _ = L.PLATE
    f.box(a, c, b, e, METAL)
    for x, z in L.PS2:
        f.disc(x, z, L.PS2_R + 1.2, METAL)
        f.disc(x, z, L.PS2_R - .6, ((30, 30, 32), .5, 1), -1.5, soft=.2)
        m = f.mask()
        for t in (30, 90, 150, 215, 325):
            m.disc(x + 3.4 * math.cos(math.radians(t)), z + 3.4 * math.sin(math.radians(t)) * .9, .55)
        m.box(x - 1.3, z - 4.6, x + 1.3, z - 2.6)
        f.put(m, ((8, 8, 8), .6, 1))
        f.box(x - 3.5, c + (e - c) - 5.5, x + 3.5, c + (e - c) - 4.7, ((60, 60, 60), .4, 1))
    for name, (x, z, hw) in L.DSUB.items():
        f.box(x - hw - L.FLANGE, z - 6.2, x + hw + L.FLANGE, z + 6.2, ((170, 170, 166), .4, 1), r=1)
        dsub(f, x, z, hw, {"parallel": 25, "serial": 25, "vga": 15}[name], name == "serial")
    f.done()


def under():
    f = Face("under", ((196, 194, 186), .55, 0))
    f.grain(.008, size=.6)
    f.box(0, 0, L.W, L.BEZEL_D, PLASTIC)
    f.done()


PRINT_DARK = ((60, 60, 62), .5, 0)


def main():
    front(), top(), side("left"), side("right"), back(), under()
    for part, mat, ao in (("black", BLACK, .75), ("dark", DARK, .6), ("rubber", RUBBER, .7), ("plastic", PLASTIC, .8), ("grey", GREY, .7),
                          ("white", WHITE, .95), ("blue", BLUE, .95), ("metal", METAL, .85), ("led_power", LED_POWER, 1), ("led_disk", LED_DISK, 1)):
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
    color = COLOR / 255 * (np.maximum(big, .02) ** .3)[..., None]
    orm = np.dstack([ao, half(RM[..., 0]) / 255, half(RM[..., 1]) / 255])
    out = os.path.join(HERE, "textures")
    sv = lambda a, n: Image.fromarray((np.clip(a, 0, 1) * 255 + .5).astype(np.uint8)).save(os.path.join(out, n))
    sv(color, "ps2_55sx_basecolor.png")
    sv(orm, "ps2_55sx_orm.png")
    sv(nm * .5 + .5, "ps2_55sx_normal.png")


main()
