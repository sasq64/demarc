"""Paint the cassette player's textures: python3 make_textures.py <workdir>
Each face is drawn as it is seen, in mm from its lower left corner."""

import os
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFont

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import layout as L
from atlas import PAD

WORK = sys.argv[1]
N, SS = L.SIZE, 3
RECTS, _ = L.pack()
FONTS = "/usr/share/fonts/liberation/Liberation%s.ttf"
STEP = 0.01  # mm of height per grey level, 128 being the surface

# colour, roughness, metal
RED = ((190, 26, 22), .32, 0)
DARK_RED = ((120, 14, 12), .4, 0)
BLACK = ((20, 20, 22), .45, 0)
SLOT = ((6, 6, 7), .6, 0)
GLASS = ((12, 14, 18), .1, 0)
SILVER = ((178, 178, 172), .32, 1)
CHROME = ((215, 215, 212), .18, 1)
WHITE = ((225, 225, 218), .5, 0)
GREY = ((150, 150, 146), .5, 0)
SHELL = ((196, 190, 172), .5, 0)

COLOR = np.zeros((N, N, 3), np.uint8)
COLOR[:] = RED[0]
RM = np.zeros((N, N, 2), np.uint8)
RM[..., 0] = 128
HEIGHT = np.full((N, N), 128, np.uint8)
MPP = np.ones((N, N), np.float32)


class Face:
    def __init__(s, part, face, mat=RED):
        s.r, s.face = RECTS[part], face
        w, h = s.r.size()
        w, h = (h, w) if s.r.rot else (w, h)
        s.size = (w - 2 * PAD, h - 2 * PAD)
        s.k = SS / s.r.mpp
        big = (s.size[0] * SS, s.size[1] * SS)
        s.col = Image.new("RGB", big, mat[0])
        s.rm = Image.new("RGB", big, (round(mat[1] * 255), round(mat[2] * 255), 0))
        s.h = Image.new("L", big, 128)
        s.d = [ImageDraw.Draw(i) for i in (s.col, s.rm, s.h)]

    def _draw(s, how, pts, mat, h, **kw):
        pts = [(x * s.k, s.col.height - y * s.k) for x, y in pts]
        if how in ("rounded_rectangle", "ellipse", "rectangle"):
            (x0, y0), (x1, y1) = pts
            pts = (min(x0, x1), min(y0, y1), max(x0, x1), max(y0, y1))
        if "width" in kw:
            kw["width"] = max(1, round(kw["width"] * s.k))
        if "radius" in kw:
            kw["radius"] = kw["radius"] * s.k
        if mat:
            getattr(s.d[0], how)(pts, fill=mat[0], **kw)
            getattr(s.d[1], how)(pts, fill=(round(mat[1] * 255), round(mat[2] * 255), 0), **kw)
        if h is not None:
            getattr(s.d[2], how)(pts, fill=round(128 + h / STEP), **kw)

    def box(s, x0, y0, x1, y1, mat, radius=0, h=None):
        s._draw("rounded_rectangle", [(x0, y0), (x1, y1)], mat, h, radius=radius)

    def disc(s, x, y, r, mat, h=None):
        s._draw("ellipse", [(x - r, y - r), (x + r, y + r)], mat, h)

    def line(s, pts, w, mat, h=None):
        s._draw("line", pts, mat, h, width=w)

    def text(s, x, y, txt, mm, mat, font="Sans-Bold", anchor="mm"):
        f = ImageFont.truetype(FONTS % font, max(5, round(mm * 1.4 * s.k)))
        at = (x * s.k, s.col.height - y * s.k)
        s.d[0].text(at, txt, font=f, fill=mat[0], anchor=anchor)
        s.d[1].text(at, txt, font=f, fill=(round(mat[1] * 255), round(mat[2] * 255), 0), anchor=anchor)

    def tint(s, x0, y0, x1, y1, rgb, share, rough):
        """Smoked glass over what is drawn there."""
        b = tuple(round(v) for v in (x0 * s.k, s.col.height - y1 * s.k, x1 * s.k, s.col.height - y0 * s.k))
        over = Image.new("RGB", (b[2] - b[0], b[3] - b[1]), rgb)
        s.col.paste(Image.blend(s.col.crop(b), over, share), b[:2])
        s.d[1].rectangle(b, fill=(round(rough * 255), 0, 0))

    def arrays(s, col, rough, metal, h):
        """Take the whole face from arrays of its supersampled size."""
        s.col = Image.fromarray(col)
        s.rm = Image.fromarray(np.dstack([rough, metal, np.zeros_like(rough)]))
        s.h = Image.fromarray(h)

    def done(s):
        r = s.r
        for src, dst in ((s.col, COLOR), (s.rm, RM), (s.h, HEIGHT)):
            im = src.resize(s.size, Image.BOX)
            if s.face in L.MIRRORED:
                im = im.transpose(Image.FLIP_LEFT_RIGHT)
            if r.rot:
                im = im.transpose(Image.ROTATE_90)
            a = np.asarray(im)
            a = a[..., :dst.shape[2]] if dst.ndim == 3 else a
            a = np.pad(a, ((PAD, PAD), (PAD, PAD)) + ((0, 0),) * (a.ndim - 2), mode="edge")
            dst[r.y:r.y + a.shape[0], r.x:r.x + a.shape[1]] = a
            MPP[r.y:r.y + a.shape[0], r.x:r.x + a.shape[1]] = r.mpp


def front():
    f = Face("front", "y-")
    X, Z = lambda x: x + L.HW, lambda z: z - L.FOOT
    for s in (-1, 1):
        f.disc(X(s * L.SPEAKER[0]), Z(L.SPEAKER[1]), L.CONE[-1][0] + 1.6, DARK_RED, h=-.3)
    x0, x1 = L.PANEL
    f.box(X(x0), Z(8), X(x1), Z(145), BLACK, radius=3, h=-.4)
    z0, z1 = L.DIAL_Z
    f.box(X(x0 + 5), Z(z0 - 1), X(x1 - 5), Z(z1 + 1), SILVER, radius=1.5)
    f.box(X(x0 + 6), Z(z0), X(x1 - 6), Z(z1), GLASS, radius=1, h=-.8)
    # The scales: FM in MHz over AM in kHz.
    for row, lo, hi, step, small, name in ((z0 + 25, 88, 108, 2, 1, "FM"), (z0 + 9, 530, 1630, 100, 50, "AM")):
        place = lambda v: X(-82 + 150 * (v - lo) / (hi - lo))
        f.text(X(x0 + 13), Z(row), name, 2.6, WHITE)
        f.text(X(x1 - 14), Z(row), "MHz" if name == "FM" else "kHz", 2.0, GREY, "Sans-Regular")
        f.line([(place(lo), Z(row - 4.2)), (place(hi), Z(row - 4.2))], .3, GREY)
        v = lo
        while v <= hi:
            long = (v - lo) % step == 0
            f.line([(place(v), Z(row - 4.2)), (place(v), Z(row - (2.6 if long else 3.4)))], .3, WHITE)
            if long and (name == "FM" or (v - lo) % 200 == 0):
                f.text(place(v), Z(row), str(v), 2.3, WHITE, "Sans-Regular")
            v += small
    f.line([(X(18), Z(z0 + 1.5)), (X(18), Z(z1 - 1.5))], .7, ((235, 60, 30), .4, 0))
    f.text(X(0), Z(91), "STEREO RADIO DOUBLE CASSETTE RECORDER", 2.2, GREY, "Sans-Regular")
    f.text(X(0), Z(12.6), "DEMARC  W-64", 3.4, SILVER, "Sans-BoldItalic")
    for i, (a, b) in enumerate(L.DOORS):  # what shows around each door
        f.box(X(a - .6), Z(L.DOOR_Z[0] - .6), X(b + .6), Z(L.DOOR_Z[1] + .6), SLOT, radius=1, h=-.6)
    f.done()


def door(i):
    f = Face(f"door_{i + 1}", "y-", BLACK)
    w, h = L.DOORS[i][1] - L.DOORS[i][0], L.DOOR_Z[1] - L.DOOR_Z[0]
    stripe = (((205, 40, 60), .4, 0), ((40, 110, 215), .4, 0))[i]
    f.box(.8, .8, w - .8, h - .8, SILVER, radius=1.2)
    f.box(1.8, 1.8, w - 1.8, h - 1.8, BLACK, radius=1)
    wx0, wy0, wx1, wy1 = 5, 11, w - 5, h - 6
    f.box(wx0, wy0, wx1, wy1, SLOT, radius=1.5, h=-.5)
    # The cassette behind the window.
    cx, cy = w / 2, (wy0 + wy1) / 2 - 1
    f.box(cx - 46, cy - 21, cx + 46, cy + 22, SHELL, radius=1.5)
    f.box(cx - 40, cy - 9, cx + 40, cy + 18, WHITE, radius=1)
    f.box(cx - 40, cy + 10, cx + 40, cy + 18, stripe)
    f.line([(cx - 36, cy + 6), (cx + 20, cy + 6)], .25, GREY)
    f.box(cx - 24, cy - 5, cx + 24, cy + 4, ((40, 32, 28), .2, 0), radius=1)
    for s in (-1, 1):
        f.disc(cx + s * 21, cy - .5, 5.6, WHITE)
        f.disc(cx + s * 21, cy - .5, 3.6, SLOT)
    f.box(cx - 30, cy - 21, cx + 30, cy - 13, ((170, 164, 148), .5, 0))
    for s in (-1, 1):
        f.disc(cx + s * 24, cy - 17, 1.6, SLOT)
    f.tint(wx0, wy0, wx1, wy1, (22, 16, 16), .5, .1)
    f.box(wx0 + 8, h - 5.2, wx1 - 8, h - 4, stripe)
    f.text(w / 2, 6, ("PLAYBACK", "RECORD / PLAYBACK")[i], 2.1, GREY, "Sans-Regular")
    f.done()


def top():
    f = Face("top", "z+")
    X, Y = lambda x: x + L.HW, lambda y: y + L.HD
    f.box(X(-106), Y(-57), X(106), Y(-32.5), BLACK, radius=2, h=-.6)
    names = ("PAUSE", "STOP/EJ", "F.FWD", "REW", "PLAY", "REC")
    for i, (a, b) in enumerate(L.KEYS):
        f.text(X((a + b) / 2), Y(-29), names[i % 6], 1.6, WHITE, "Sans-Regular")
    for x0, x1 in ((-224, -128), (128, 224)):
        f.box(X(x0), Y(-42), X(x1), Y(16), BLACK, radius=2.5, h=-.3)
    f.text(X(-176), Y(11), "GRAPHIC EQUALIZER", 2.0, GREY, "Sans-Regular")
    for i, (hz, at) in enumerate((("100", -2), ("300", -9), ("1k", -16), ("3k", -7), ("10k", 0))):
        x = -210 + i * 17
        f.line([(X(x), Y(-30)), (X(x), Y(6))], 1.8, SLOT, h=-.8)
        f.box(X(x - 5), Y(at - 2.6), X(x + 5), Y(at + 2.6), SILVER, radius=.8, h=1.0)
        f.line([(X(x - 4), Y(at)), (X(x + 4), Y(at))], .4, BLACK)
        f.text(X(x), Y(-37), hz, 1.7, GREY, "Sans-Regular")
    f.text(X(176), Y(11), "VOLUME", 2.0, GREY, "Sans-Regular")
    f.line([(X(142), Y(3)), (X(210), Y(3))], 1.8, SLOT, h=-.8)
    f.box(X(181), Y(-2), X(187), Y(8), SILVER, radius=.8, h=1.0)
    for x, name, labels in ((152, "FUNCTION", "TAPE  RADIO"), (200, "BAND", "FM  AM")):
        f.text(X(x), Y(-12), name, 1.7, GREY, "Sans-Regular")
        f.box(X(x - 9), Y(-25), X(x + 9), Y(-19), SLOT, radius=1, h=-.8)
        f.box(X(x - 8), Y(-24.4), X(x - 1), Y(-19.6), SILVER, radius=.6, h=.8)
        f.text(X(x), Y(-33), labels, 1.6, WHITE, "Sans-Regular")
    f.done()


def back():
    f = Face("back", "y+")
    w, h = L.W, L.H - L.FOOT
    for x0 in (30, w - 150):  # vents
        for i in range(9):
            f.box(x0, h - 28 - i * 7, x0 + 120, h - 25 - i * 7, SLOT, radius=1.2, h=-1.0)
    f.box(w / 2 - 80, 14, w / 2 + 80, 76, None, radius=3, h=-.25)  # the battery lid
    f.box(w / 2 - 79.4, 14.6, w / 2 + 79.4, 75.4, None, radius=2.6, h=0)
    f.box(w / 2 - 14, 70, w / 2 + 14, 76, DARK_RED, radius=1.5, h=-.5)
    f.box(w / 2 - 45, 100, w / 2 + 45, 130, SILVER, radius=1)
    f.text(w / 2, 123, "DEMARC  W-64", 3.0, BLACK)
    for i, t in enumerate(("STEREO RADIO DOUBLE CASSETTE RECORDER", "AC 220 V ~ 50 Hz 14 W    DC 9 V (R20 x 6)")):
        f.text(w / 2, 115 - i * 6, t, 1.7, BLACK, "Sans-Regular")
    f.box(w - 60, 18, w - 34, 34, BLACK, radius=2, h=-1.2)
    f.done()


def side(part, face):
    f = Face(part, face)
    f.line([(L.D / 2, 0), (L.D / 2, L.H)], .7, DARK_RED, h=-.3)  # where the halves of the case meet
    f.done()


def speaker():
    """Both speakers: a perforated grille over the cone, in a bright ring."""
    f = Face("speaker", "y-")
    arc = L.cone_arc()
    n, k = f.size[0] * SS, f.k
    c = (arc[-1] + 1) * k
    yy, xx = np.mgrid[0:n, 0:n].astype(np.float32)
    x, y = (xx + .5 - c) / k, (n - yy - .5 - c) / k
    rho = np.hypot(x, y)
    # The holes, in rows that are shifted by half a pitch in turn.
    pitch, hole = 2.3, 0.82
    row = np.round(y / (pitch * .866))
    dx = x - (np.round(x / pitch - row % 2 * .5) + row % 2 * .5) * pitch
    holes = np.clip((hole - np.hypot(dx, y - row * pitch * .866)) * k + .5, 0, 1)
    # What shows through: the dust cap, the cone and its surround.
    cone = np.where(rho < 14, 150, np.where(rho < 43, 100 - rho, np.where(rho < 48, 34, 14))).astype(np.float32)
    mesh = np.float32(34)
    grille = rho < arc[2]
    col = np.zeros((n, n, 3), np.float32)
    col[:] = BLACK[0]
    col[grille] = (mesh + (cone - mesh) * holes)[grille][:, None] * np.array((1, 1, 1.04), np.float32)
    ring = (rho >= arc[2]) & (rho < arc[5])
    brushed = 1 + .06 * np.sin(np.arctan2(y, x) * 90)
    col[ring] = (np.array(SILVER[0], np.float32) * brushed[..., None])[ring]
    col[(rho >= arc[4]) & (rho < arc[5])] *= .8
    rough = np.where(ring, SILVER[1], np.where(grille, .5, BLACK[1]))
    metal = np.where(ring | grille, 1 - holes * grille, 0)
    h = 128 - holes * grille * (.5 / STEP)
    f.arrays(col.clip(0, 255).astype(np.uint8), (rough * 255).astype(np.uint8), (metal * 255).astype(np.uint8), h.clip(0, 255).astype(np.uint8))
    f.done()


def knob():
    f = Face("knob", "x+", SILVER)
    rad, far = L.KNOB[0], L.KNOB[1]
    c = rad + far + 1
    f.disc(c, c, rad - 4, CHROME)
    f.line([(c, c + 3), (c, c + rad - 5)], 1.0, BLACK, h=-.3)
    f.done()


def flat(part, mat):
    f = Face(part, "y-", mat)
    f.done()


def main():
    front(), top(), back(), speaker(), knob()
    for i in range(2):
        door(i)
    side("left", "x-"), side("right", "x+"), flat("under", DARK_RED)
    for part, mat in (("black", BLACK), ("chrome", CHROME), ("key", SILVER), ("rec", ((200, 40, 30), .35, 0)), ("red", RED)):
        flat(part, mat)
    H = (HEIGHT.astype(np.float32) - 128) * STEP
    gx = (np.roll(H, -1, 1) - np.roll(H, 1, 1)) / (2 * MPP)
    gy = (np.roll(H, -1, 0) - np.roll(H, 1, 0)) / (2 * MPP)
    nm = np.stack([-gx, gy, np.ones_like(H)], -1)
    nm /= np.linalg.norm(nm, axis=-1, keepdims=True)
    ao = np.clip(np.load(os.path.join(WORK, "ao.npy"))[::-1], 0, 1)
    color = COLOR / 255 * (np.maximum(ao, .02) ** .3)[..., None]
    orm = np.dstack([ao, RM[..., 0] / 255, RM[..., 1] / 255])
    out = os.path.join(HERE, "textures")
    sv = lambda a, n: Image.fromarray((np.clip(a, 0, 1) * 255 + .5).astype(np.uint8)).save(os.path.join(out, n), optimize=True)
    sv(color, "boombox_basecolor.png")
    sv(orm, "boombox_orm.png")
    sv(nm * .5 + .5, "boombox_normal.png")


main()
