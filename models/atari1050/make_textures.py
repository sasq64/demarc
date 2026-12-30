"""Paint the Atari 1050's textures: python3 make_textures.py <workdir>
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
RNG = np.random.default_rng(1050)

REGULAR, BOLD, BOLD_ITALIC = ("liberation/LiberationSans-%s.ttf" % k for k in ("Regular", "Bold", "BoldItalic"))
LIGHT, MONO = "gsfonts/URWGothic-Book.otf", "liberation/LiberationMono-Regular.ttf"

# colour, roughness, metal
CASE = ((214, 207, 188), .56, 0)
CASE_LIT = ((219, 212, 194), .56, 0)
BROWN = ((52, 41, 33), .5, 0)
BROWN_LIT = ((71, 58, 48), .45, 0)
SHADOW = ((48, 43, 37), .8, 0)
VENT = ((38, 35, 31), .85, 0)
BLACK = ((21, 22, 23), .46, 0)
DIMPLE = ((26, 27, 28), .16, 0)
DARK = ((6, 6, 6), .9, 0)
SILVER = ((198, 199, 197), .34, 1)
INK = ((24, 24, 27), .5, 1)  # print on the band stays metal
LEVER = ((38, 38, 39), .36, 0)
GRIP = ((44, 44, 45), .36, 0)
KNOB = ((52, 54, 56), .45, 0)
RING = ((14, 14, 15), .5, 0)
SOCKET = ((24, 24, 25), .45, 0)
SOCKET_LIT = ((36, 36, 37), .45, 0)
PIN = ((176, 174, 166), .35, 0)
WHITE = ((225, 225, 220), .5, 0)
RUBBER = ((36, 36, 37), .85, 0)
PAPER = ((226, 215, 184), .5, 0)
PRINT = ((30, 30, 34), .5, 0)
LED = ((112, 18, 14), .14, 0)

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
    f = Face("front", BROWN)
    X = lambda x: x + L.HW
    grain(f, .012, .3)
    a, b, c, e, _ = L.INSET
    lip = L.LIP
    # The lip's inner edge, and the black bezel with its coarse grain
    f.box(X(a), c, X(b), e, BLACK)
    grain(f, .03, .22, (X(a), c, X(b), e), tone=.06)
    x, z, r = L.DRIVE_LED
    f.disc(X(x), z, r + .9, RING, h=-.3, soft=.15)
    # The lettering over the switch stands out of the panel
    x0, x1, z, cap = L.POWER_TEXT
    for t, at, anchor in (("OFF", x0, "l"), ("POWER", (x0 + x1) / 2 - .5, "m"), ("ON", x1, "r")):
        m = f.mask().text(X(at), z, t, cap, font=BOLD, anchor=anchor)
        f.put(m, BROWN_LIT, h=.35, soft=.06)
    # The pod: the switch's window and the light's hole
    a, b, c, e = L.SWITCH
    f.box(X(a), c, X(b), e, DARK, h=-1.2, r=.4, soft=.12)
    x, z, r = L.POWER_LED
    f.disc(X(x), z, r + 1.3, BROWN, h=-.5, soft=.3)
    f.disc(X(x), z, r + .5, DARK, h=-.6, soft=.1)
    f.done()


def band():
    f = Face("band", SILVER)
    w, h = f.big
    brush = RNG.normal(0, 1, (h, 1)).astype(np.float32).repeat(w, 1) * .6 + RNG.normal(0, 1, (h, w // 64 + 1)).astype(np.float32).repeat(64, 1)[:, :w] * .4
    f.col = Image.fromarray(np.clip(np.asarray(f.col, np.float32) * (1 + brush[..., None] * .035), 0, 255).astype(np.uint8))
    f.h = Image.fromarray(np.asarray(f.h) + brush * .0025)
    x0, x1, split, y, cap = L.BAND_TEXT
    f.put(f.mask().text(x0, y, "ATARI", cap, font=BOLD, anchor="l", width=split - x0 - 1.0, bold=.25), INK)
    f.put(f.mask().text(x1, y, "1050", cap, font=LIGHT, anchor="r", width=x1 - split - .6), INK)
    f.done()


def top():
    f = Face("top")
    grain(f, .01, .3, tone=.006)
    f.box(0, 0, L.W, L.PANEL_D, BROWN)
    f.box(0, L.PANEL_D - .25, L.W, L.PANEL_D + .25, SHADOW, h=-.3, soft=.1)
    f.box(0, L.BAND_D - .3, L.W, L.BAND_D + .3, SHADOW, h=-.3, soft=.1, share=.7)
    f.done()


def side(chart):
    f = Face(chart)
    Yc = (lambda y: L.D - y) if chart == "left" else (lambda y: y)
    grain(f, .01, .3, tone=.006)
    top, zs = L.H - L.CHAMFER_TOP, (0, L.SIDE[1], L.H - L.CHAMFER_TOP, L.H)
    edge = [(Yc(L.brown_to(z)), z) for z in zs]
    f.put(f.mask().poly([(Yc(0), 0)] + edge + [(Yc(0), L.H)]), BROWN)
    f.put(f.mask().line(edge, .5, cap=False), SHADOW, h=-.3, soft=.1)
    f.box(Yc(L.brown_to(L.SEAM)) if chart == "right" else 0, L.SEAM - .9, L.D if chart == "right" else Yc(L.brown_to(L.SEAM)), L.SEAM + .1, SHADOW, h=-.8, soft=.15)
    f.done()


def back():
    f = Face("back")
    grain(f, .01, .3, tone=.006)
    r0, r1, r2, r3 = L.RECESS
    side_, edge, _ = L.RECESS_IN
    a, b, c, e = L.SELECT
    f.box(a - .6, c - .6, b + .6, e + .6, SHADOW, h=-.4, soft=.15, share=.4)
    f.box(a, c, b, e, DARK, h=-1.5, soft=.12)
    f.box(a + 1.2, c + 1.2, b - 1.2, c + (e - c) * .55, SOCKET)
    for i in range(2):
        x = a + 2.6 + i * (b - a - 5.2) / 2
        f.box(x, c + 2.0, x + 2.2, c + 4.4, WHITE)
    for a, b, c, e in L.SIO:
        f.box(a - .7, c - .7, b + .7, e + .7, SHADOW, h=-.4, soft=.15, share=.4)
        m = f.mask().poly([(a, e), (b, e), (b, c + 3), (b - 2.2, c), (a + 2.2, c), (a, c + 3)])
        f.put(m, SOCKET, h=-2.0, soft=.15)
        f.put(f.mask().poly([(a + 1.6, e - 1.6), (b - 1.6, e - 1.6), (b - 1.6, c + 5.2), (a + 1.6, c + 5.2)]), DARK)
        f.box(a + 1.6, c + 1.4, b - 1.6, c + 4.6, SOCKET_LIT, h=.4, soft=.2)
        for row, n in ((0, 7), (1, 6)):
            for k in range(n):
                x = (a + b) / 2 + (k - (n - 1) / 2) * 3.3
                z = e - 4.6 - row * 3.4
                f.disc(x, z, .62, PIN)
                f.box(x - .35, z - 2.2, x + .35, z, PIN, share=.6)
    x, z, r = L.POWER_IN
    f.disc(x, z, r + .8, SHADOW, h=-.4, soft=.15, share=.4)
    f.disc(x, z, r, SOCKET, h=-1.5, soft=.12)
    f.disc(x, z, r * .62, DARK, h=-1.5, soft=.1)
    f.disc(x, z, r * .2, PIN)
    # The raised lettering
    cap, z = L.BACK_TEXT
    for t, (x0, x1) in zip(("DRIVE SELECT", "I/O CONNECTORS", "POWER  IN"), L.BACK_WORDS):
        f.put(f.mask().text((x0 + x1) / 2, z, t, cap, font=BOLD, width=x1 - x0), CASE_LIT, h=.3, soft=.06)
    b0, b1 = L.BACK_BRACKET
    w0, w1 = L.BACK_WORDS[1]
    for xa, xb in ((b0, w0 - 1.6), (w1 + 1.6, b1)):
        end = xa if xa == b0 else xb
        f.put(f.mask().line([(xa, z + .6), (xb, z + .6)], .7).line([(end, z + .6), (end, z - 1.8)], .7), CASE_LIT, h=.3, soft=.06)
    f.box(0, L.SEAM - .9, L.W, L.SEAM + .1, SHADOW, h=-.8, soft=.15)
    f.done()


def under():
    f = Face("under")
    grain(f, .01, .4)
    f.box(0, 0, L.W, L.SIDE[0] + 6, BROWN)
    # The small slots along the back's lower edge
    first, pitch, n, w = L.LOW_VENTS
    for i in range(n):
        x = L.W - (first + i * pitch)
        f.box(x - w / 2, L.D - L.STEP - L.BACK_CHAMFER + .6, x + w / 2, L.D - L.STEP - .5, VENT, h=-1.0, soft=.12, r=.3)
    # The slots in the cut edges along the sides, and the screws' holes
    first, pitch, n, w = L.UNDER_VENTS
    for i in range(n):
        y = first + i * pitch
        for x0, x1 in ((L.STEP + 2.2, L.STEP + L.CHAMFER_BOTTOM - .8), (L.W - L.STEP - L.CHAMFER_BOTTOM + .8, L.W - L.STEP - 2.2)):
            f.box(x0, y - w / 2, x1, y + w / 2, VENT, h=-1.2, soft=.12, r=.3)
    for x, y, r in L.SCREWS:
        for xx in (x, L.W - x):
            f.disc(xx, y, r, VENT, h=-1.2, soft=.2)
    # The label in its moulded frame, as seen from below with the front nearest
    a, b, c, e = L.LABEL
    m = L.LABEL_WELL
    f.box(a - m, c - m - 3, b + m, e + m + 3, SHADOW, h=-.3, soft=.12, share=.1, r=1)
    f.box(a, c, b, e, PAPER, h=.05, r=2.5, soft=.05)
    put = lambda x, y, t, cap, font=REGULAR, anchor="l": f.put(f.mask().text(a + x, e - y, t, cap, font=font, anchor=anchor), PRINT)
    put(5, 7, "ATARI 1050", 1.9)
    f.put(f.mask().box(a + 5, e - 21.5, a + 38, e - 10.5, r=.5).box(a + 5.4, e - 21.1, a + 37.6, e - 10.9, r=.3, fill=0), PRINT)
    put(6.5, 13, "FCC ID: BPA83A1050", 1.5)
    put(6.5, 16, "ATARI, INC.", 1.5)
    put(6.5, 19, "MADE IN HONG KONG", 1.5)
    put(b - a - 6, 17, "ATARI", 3.0, BOLD, "r")
    for k, t in enumerate(("CERTIFIED TO COMPLY WITH THE LIMITS FOR A CLASS B COMPUTING DE-", "VICE PURSUANT TO SUBPART J OF PART 15 OF FCC RULES. SEE INSTRUC-",
                           "TIONS IF INTERFERENCE TO RADIO RECEPTION IS SUSPECTED.")):
        put(5, 28.5 + k * 2.6, t, 1.3)
    put(5, 42, "SERIAL NO.", 1.6)
    put(5, 49, "83A  FF   15299", 3.0, MONO)
    f.done()


def grip():
    f = Face("grip", GRIP)
    grain(f, .02, .3, tone=.04)
    x = L.HUB[0] + 5.5
    while x < L.GRIP[1] - L.GRIP[0] - 1:  # the ribs across the ridge
        f.box(x, 0, x + .7, 2 * L.GRIP[2], LEVER, h=-.45, soft=.18)
        x += 1.9
    f.done()


def main():
    front(), band(), top(), side("left"), side("right"), back(), under(), grip()
    for part, mat, ao in (("black", BLACK, .8), ("dark", DARK, .5), ("brown", BROWN, .85), ("case", CASE, .85), ("rubber", RUBBER, .7), ("silver", SILVER, 1),
                          ("lever", LEVER, .9), ("dimple", DIMPLE, .85), ("vent", VENT, .55), ("knob", KNOB, .9), ("led_power", LED, 1), ("led_drive", LED, 1)):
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
    sv(color, "1050_basecolor.png")
    sv(orm, "1050_orm.png")
    sv(nm * .5 + .5, "1050_normal.png")


main()
