"""Paint the 1702 atlas from the triangles and occlusion build_1702.py dumped.
  python make_textures.py <workdir>   (needs pillow and numpy)"""

import os
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

sys.dont_write_bytecode = True
import layout as L

HERE = os.path.dirname(os.path.abspath(__file__))
WORK = sys.argv[1]
FONTS = "/usr/share/fonts/"
SANS, SANS_BOLD, LOGO_FONT = (FONTS + f for f in ("liberation/LiberationSans-Regular.ttf", "liberation/LiberationSans-Bold.ttf", "noto/NotoSans-Bold.ttf"))
SIZE = 4096
srgb = lambda *c: np.array(c, np.float32) / 255

CASE, FRAME, BACK, DARK = srgb(198, 184, 169), srgb(40, 35, 35), srgb(41, 37, 36), srgb(14, 13, 12)
SILVER, LOGO, INK, PRINT = srgb(204, 193, 180), srgb(128, 114, 102), srgb(28, 27, 26), srgb(226, 226, 220)
PAL = dict(
    rim=(srgb(13, 13, 13), .45, 0), black=(srgb(20, 20, 21), .5, 0), metal=(srgb(186, 186, 180), .32, .8), window=(srgb(16, 15, 15), .25, 0),
    red=(srgb(176, 30, 34), .4, 0), yellow=(srgb(218, 190, 34), .4, 0), white=(srgb(226, 226, 220), .4, 0), button=(srgb(116, 88, 70), .5, 0),
    led=(srgb(120, 14, 12), .15, 0), dark=(DARK, .9, 0), plate=(srgb(24, 24, 24), .4, 0), silver=(SILVER, .38, .75))
STRIPES = (srgb(226, 96, 62), srgb(236, 160, 56), srgb(238, 206, 66), srgb(104, 186, 104), srgb(96, 170, 214))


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


def front_decals():
    """Dark print, white print and the frame's line, over the front in (x, z)."""
    b = (-190, 190, 5, 64)
    ink, white = Canvas(*b, 24), Canvas(*b, 24)
    cbm_logo(ink, None, -53.7, 52.6, 8.0)
    ink.text("commodore", -42.6, 53.3, 4.4, LOGO_FONT, 47.6, .08, anchor="l")
    x0, x1, z0, z1 = L.MODEL
    ink.text("VIDEO MONITOR", x0 + 5, z0 + 7.7, 2.5, SANS_BOLD, 41, .05, anchor="l")
    ink.text("MODEL  1702", x0 + 5, z0 + 3.2, 2.5, SANS_BOLD, 33, .05, anchor="l")
    for x, z, _, name in L.FRONT_RCA:
        ink.text(name, x, z - 10.4, 2.1, SANS, 9.4)
    ink.text("POWER", *L.POWER_TEXT, 2.5, SANS, 13.2)
    white.text("POWER", L.LED[0], L.LED[1] - 5.4, 1.3, SANS_BOLD, 7.6)
    return ink, white


def rating_decal():
    """White print on the neck, in (-x, z), and what is dark again on it."""
    x0, x1, z0, z1 = -68, 68, 137, 253
    c, d = Canvas(x0, x1, z0, z1, 32), Canvas(x0, x1, z0, z1, 32)
    c.rrect(x0 + 1, x1 - 1, z0 + 1, z1 - 1, 1.5, .45)
    cbm_logo(c, None, -60, 244.5, 8.6)
    c.text("commodore", -49.5, 244.3, 6.2, LOGO_FONT, 66, anchor="l")
    c.text("MODEL   NO.  1702", -61, 234, 5.4, SANS, 102, anchor="l")
    c.text("AC 120V       60Hz  0.85A", -60, 225.8, 4.0, SANS, 107, anchor="l")
    c.text("WARNING:SHOCK HAZARD-DO NOT OPEN.", -61.5, 214.2, 3.3, SANS_BOLD, 102.5, anchor="l")
    c.text("AVIS:RISQUE DE CHOC ELECTRIQUE-NE PAS OUVRIR.", -61.5, 207, 3.3, SANS_BOLD, 127, anchor="l")
    c.text("CAUTION:", -61, 199.3, 3.1, SANS_BOLD, 19, anchor="l")
    for i, s in enumerate(("TO PREVENT ELECTRIC SHOCK, DO NOT REMOVE COVER.", "NO USER SERVICEABLE PARTS INSIDE. REFER SERVICING", "TO QUALIFIED SERVICE PERSONNEL.")):
        c.text(s, -41, 199.8 - 4.1 * i, 1.7, SANS, None, .04, anchor="l")
    c.text("CERTIFICATION:", -61, 185, 3.1, SANS_BOLD, 34, anchor="l")
    c.text("PRODUCT COMPLIES WITH DHHS RULE 21 CFR", -24.5, 185.2, 1.7, SANS, None, .04, anchor="l")
    c.text("SUBCHAPTER J APPLICABLE AT DATE OF MANUFACTURE.", -16, 181, 1.7, SANS, None, .04, anchor="l")
    c.text("MANUFACTURED AT IWAI PLANT, COMMODORE BUSINESS MACHINES INC.", -61, 174.3, 1.7, SANS, 99, .04, anchor="l")
    c.text("1200 WILSON DRIVE WEST CHESTER, PA 19380", -60, 169.2, 1.7, SANS, 66, .04, anchor="l")
    c.text("MANUFACTURED", -55, 153.2, 2.6, SANS_BOLD, 31, anchor="l")
    c.text("SERIAL   NO", -55, 143.2, 2.6, SANS_BOLD, 23, anchor="l")
    c.rrect(-22, 32, 149, 157.5, .2)
    c.rrect(-22, 32, 139.2, 147.2, .2)
    c.line([(-9, 139.2), (-9, 147.2)], .25, 0)
    d.text("MARCH 1984", 5, 153.2, 2.0, SANS, 26)
    d.text("XC", -15.5, 143.2, 2.6, SANS_BOLD, 6.5)
    d.text("1 0 4 7 3 1 2   (T)", 11.5, 143.2, 2.1, SANS, 36)
    c.ring(38.5, 160.3, 4.4, .4)
    c.text("U", 37.2, 161.3, 3.2, SANS_BOLD)
    c.text("L", 40.3, 159.0, 3.2, SANS_BOLD)
    c.text("LISTED", 45.5, 162.6, 2.6, SANS_BOLD, 14.5, anchor="l")
    c.text("277C", 45.5, 157.3, 2.6, SANS_BOLD, 10.5, anchor="l")
    c.text("MADE IN JAPAN", 36, 141.4, 1.7, SANS_BOLD, 25, anchor="l")
    return c, d


def plate_decal():
    """The print of the rear sockets, in (-x, z) from the plate's middle and bottom, at 1 / PLATE_SCALE."""
    k = L.PLATE_SCALE
    x0, x1, z0, z1 = L.PLATE
    m, hw = (x0 + x1) / 2, (x1 - x0) / 2 / k
    c = Canvas(-hw, hw, 0, (z1 - z0) / k, 40)
    at = lambda x, z: ((-x - m) / k, (z - z0) / k)

    def box(a, b, name, w):
        c.rrect(-hw + 5, hw - 5, a, b, .2, .4)
        c.poly([(-w / 2 - 1.5, b - 1), (w / 2 + 1.5, b - 1), (w / 2 + 1.5, b + 1), (-w / 2 - 1.5, b + 1)], 0)
        c.text(name, 0, b, 2.3, SANS, w)

    a = at(*L.REAR_RCA[0][:2])[1]
    box(a - 12, a + 14, "AUDIO", 13.5)
    a = at(*L.REAR_RCA[1][:2])[1]
    box(a - 12.5, a + 21, "COMMODORE VIDEO", 41)
    for x, z, col in L.REAR_RCA[1:]:
        u, v = at(x, z)
        c.text("LUMA" if col == "yellow" else "CHROMA", u, v + 10.5, 2.3, SANS, 12 if col == "yellow" else 18.5)
    u, v = at(*L.SWITCH)
    c.text("SIGNAL  SELECT", u, v + 7.2, 2.3, SANS, 33)
    c.text("FRONT", u - 14.5, v, 2.3, SANS, 14.5)
    c.text("REAR", u + 14, v, 2.3, SANS, 11.5)
    return c, at


def fcc_decal():
    x0, x1, z0, z1 = 106, 169, 156, 212
    c = Canvas(x0, x1, z0, z1, 40)
    for i, s in enumerate(("CERTIFIED TO COMPLY WITH THE", "LIMITS FOR A CLASS B COMPUTING", "DEVICE PURSUANT TO SUBPART J", "OF PART 15 OF FCC RULES.",
                           "SEE INSTRUCTIONS IF INTERFERENCE", "TO RADIO RECEPTION IS SUSPECTED.")):
        c.text(s, x0 + 5.5, z1 - 4.5 - 3.5 * i, 1.6, SANS, None, .04, anchor="l")
    c.rrect(x0 + 23, x1 - 2, z0 + 2, z0 + 19.5, .2, .35)
    for i, s in enumerate(("FCC ID:ASBOY008", "VICTOR COMPANY OF", "JAPAN,LTD.", "MADE IN JAPAN.")):
        c.text(s, x0 + 25, z0 + 16.2 - 3.6 * i, 1.6, SANS, None, .04, anchor="l")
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


def within(x, a, b, soft=.15):
    return step(a - soft, a + soft, x) * (1 - step(b - soft, b + soft, x))


def rect_sd(x, z, x0, x1, z0, z1, r=1.0):
    dx, dz = np.abs(x - (x0 + x1) / 2) - ((x1 - x0) / 2 - r), np.abs(z - (z0 + z1) / 2) - ((z1 - z0) / 2 - r)
    return np.hypot(np.maximum(dx, 0), np.maximum(dz, 0)) + np.minimum(np.maximum(dx, dz), 0) - r


def slots(u, v, pitch, width, v0, v1, thin=0.0):
    """Slots along v, repeated along u."""
    return line((u + 1000 * pitch) % pitch - pitch / 2, width - thin, .16) * within(v, v0, v1)


def screw(c, hh, x, z, x0, z0, r=3.4):
    d = np.hypot(x - x0, z - z0)
    c[:] = mix(c, DARK, 1 - step(r + 1.6, r + 1.9, d))
    c[:] = mix(c, srgb(120, 118, 110), 1 - step(r - .2, r, d))
    v = np.maximum(line(x - x0, .9) * (np.abs(z - z0) < r - .8), line(z - z0, .9) * (np.abs(x - x0) < r - .8))
    c[:] = mix(c, DARK, v)
    hh -= .5 * (d < r + 1.8)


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
    aoe[is_("foot") | is_("recess")] = .1
    for n, (c, r, m) in PAL.items():
        k = is_(n)
        col[k], rough[k], metal[k] = c, r, m

    # ---- plastics
    light = is_("case") | is_("strip") | is_("grille") | is_("foot") | is_("recess")
    k = np.where(light | is_("frame") | is_("back") | is_("label"))[0]
    p, n, m = pos[k], nrm[k], mat[k]
    x, y, z = p.T
    im = lambda s: m == mats.index(s)
    dk, fr = im("back") | im("label"), im("frame")
    c = np.where(dk[:, None], BACK, np.where(fr[:, None], FRAME, CASE)).astype(np.float32)
    blot = noise(p, 45, 3) + .5 * noise(p, 14, 4)
    fine = .6 * noise(p, .5, 1) + .4 * noise(p, .27, 2)
    coarse = .7 * noise(p, 1.3, 5) + .4 * noise(p, .6, 6)
    c *= (1 + .012 * blot + .014 * fine + .03 * coarse * dk)[:, None]
    hh = fine * .012 * ~dk + coarse * .03 * dk
    r = .55 + .03 * blot + .05 * fine - .1 * dk

    case = im("case")
    line_ = lambda v, wd=.6, a=.8: (hh.__isub__(.35 * v * a), c.__setitem__(slice(None), mix(c, CASE * .35, a * v)))
    line_(line(y - L.SEAM_Y, .6) * case)
    line_(line(y - L.SLEEVE_Y, .8) * (case | im("back")) * (n[:, 1] < .5))

    # ---- sides: ribs, and the slots in the handle's recess
    side = case & (np.abs(n[:, 0]) > .7) & (y > L.SEAM_Y + 1) & (y < L.SLEEVE_Y)
    z0, z1, cnt = L.RIBS
    g = slots(z - z0, z, (z1 - z0) / cnt, 1.5, z0 - .5, z1 + .5) * side
    hh -= .5 * g
    c = mix(c, CASE * .62, .8 * g)
    line_(np.maximum(line(z - z0 + 1.5, .5), line(z - z1 - 1.5, .5)) * side)
    rc = im("recess")
    y0, y1, a, b, d = L.HANDLE
    inner = rc & (np.abs(n[:, 0]) > .7)
    v = slots(z - a, z, (z1 - z0) / cnt, 2.2, a + 2.5, b - 1) * (1 - line((y - y0) % 13.5 - 6.75, 2.4)) * within(y, y0 + 4, y1 - 4) * inner
    c = mix(c, CASE * .8, rc * .6)
    c = mix(c, DARK, v)
    hh -= .6 * v

    # ---- the grille on top
    gr = im("grille")
    hw, y0, y1, on, _ = L.GRILLE
    top = gr & (n[:, 2] > .7)
    v = slots(y - y0 - 9, x, L.GRILLE_PITCH, 3.0, -hw + 7, hw - 7) * within(y, y0 + 12, y1 + on - 14) * top
    c = mix(c, srgb(52, 48, 42), .9 * v)
    hh -= .9 * v
    r = r * (1 - v) + .85 * v
    line_(line(rect_sd(x, y, -hw + 4, hw - 4, y0 + 8, y1 + on - 2, 1.0), .5) * top, a=.5)

    # ---- the rear cover's slots
    bk = im("back")
    w0 = L.WALL_Y
    slope = bk & (n[:, 2] > .2) & (y > 198) & (y < w0 - 1) & (z < L.BLOCK[3] + 18)
    v = slots(x, y, 7.0, 3.2, 243, w0 - 8) * within(np.abs(x), -1, 152) * slope
    hole = slope * within(x, 100, 152, .4) * within(y, 239, 268, .4)
    low = bk & (np.abs(y - L.TIERS[0]) < 1.5) & (n[:, 1] > .5)
    v = np.maximum(v, slots(x, z, 7.0, 3.2, 43, 60) * within(np.abs(x), 16, 150) * low)
    low = bk & (np.abs(y - L.TIERS[1]) < 1.5) & (n[:, 1] > .5)
    v = np.maximum(v, slots(x, z, 7.0, 3.2, 23, 33) * within(np.abs(x), 16, 140) * low)
    wall = bk & (n[:, 1] > .8) & (np.abs(y - w0) < 1)
    v = np.maximum(v, slots(x, z, 7.0, 3.2, 77, 91) * within(np.abs(x), 10, 152) * wall)
    v = np.maximum(v, slots(x, z, 7.0, 3.2, 95, 111) * within(np.abs(x), 108, 152) * wall)
    nk = bk & (y > w0 + 6) & (np.abs(n[:, 2]) > .5)
    v = np.maximum(v, slots(x, y, 7.0, 3.2, w0 + 14, L.NECK[6] - 10) * within(np.abs(x), -1, 60) * nk)
    v = np.maximum(v, hole)
    c = mix(c, DARK, .92 * v)
    hh -= .8 * v
    r = r * (1 - v) + .9 * v
    q = np.where(wall)[0]
    cq, hq = c[q], hh[q]
    for sx, sz, sr in L.SCREWS:
        screw(cq, hq, x[q], z[q], sx, sz, sr)
    c[q], hh[q] = cq, hq
    q = np.where(bk & (n[:, 1] > .8) & (np.abs(y - L.BLOCK[2]) < 1))[0]
    cq, hq = c[q], hh[q]
    screw(cq, hq, x[q], z[q], 0, L.BLOCK[4] - 14, 3.0)
    c[q], hh[q] = cq, hq

    # ---- print on the back
    lb = im("label")
    q = np.where(lb & (y > L.NECK[6]))[0]
    ink, hole = rating_decal()
    k_ = (L.RATING[1] - L.RATING[0]) / 136
    u_, v_ = -x[q] / k_, (z[q] - (L.RATING[2] + L.RATING[3]) / 2) / k_ + 195
    v = np.clip(ink.at(u_, v_) - hole.at(u_, v_), 0, 1)
    c[q] = mix(np.broadcast_to(srgb(17, 17, 18), (len(q), 3)), PRINT, v)
    hh[q], r[q] = 0, .3
    q = np.where(lb & (y < L.NECK[6]))[0]
    f0, f1, g0, g1 = L.FCC
    v = fcc_decal().at(106 + (-x[q] - f0) / (f1 - f0) * 63, 156 + (z[q] - g0) / (g1 - g0) * 56)
    c[q] = mix(c[q] * .6, PRINT, v)
    sd = rect_sd(-x[q], z[q], L.FCC[0] - .6, L.FCC[1] + .6, L.FCC[2] - .6, L.FCC[3] + .6, 1.5)
    c[q] = mix(c[q], DARK, .5 * line(sd + .6, .5))

    # ---- the front below the bezel
    st = im("strip") & (n[:, 1] < -.3)
    q = np.where(st)[0]
    ink, white = front_decals()
    X, Z = x[q], z[q]
    door = line(rect_sd(X, Z, *L.DOOR, .8), .55) * (Z < L.CHIN_Z) * (y[q] > L.DOOR_Y - 1)
    jack = (y[q] < L.JACK_Y + 1) & (Z < L.CHIN_Z)
    hh[q] -= .35 * door
    c[q] = mix(c[q], CASE * .38, .85 * door)
    for jx, jz, _, _ in L.FRONT_RCA:
        d = np.hypot(X - jx, Z - jz) * jack
        well = (1 - step(7.3, 7.8, d)) * jack
        c[q] = mix(c[q], CASE * (.62 + .04 * d)[:, None], well)
        hh[q] -= .8 * well * (1 - step(5.5, 7.8, d))
    c[q] = mix(c[q], srgb(70, 64, 58), ink.at(X, Z))
    r[st] -= .04
    col[k], rough[k], h[k] = c, r, hh

    # ---- the plates
    ink, white = front_decals()
    q = np.where(is_("silver"))[0]
    X, Z = pos[q, 0], pos[q, 2]
    brush = noise(pos[q] * np.array([.04, 1, 4], np.float32), .5, 8)
    logo = X < 60
    c = np.where(logo[:, None], LOGO, SILVER) * (1 + .05 * brush)[:, None]
    x0, x1, z0, z1 = L.STRIPES
    f = (z1 - Z) / (z1 - z0) * (4 + L.STRIPE_BAR)
    band = within(X, x0, x1) * within(Z, z0, z1) * (f % 1 < L.STRIPE_BAR)
    c = np.where(band[:, None] > .5, np.array(STRIPES)[np.clip(f.astype(int), 0, 4)], c)
    front = nrm[q, 1] < -.5
    col[q] = mix(c, np.where(logo[:, None], srgb(228, 224, 216), INK), ink.at(X, Z) * front)
    rough[q] = np.where(logo, .38 + .08 * brush, .5)
    metal[q] = np.where(logo, .75, 0)
    q = np.where(is_("window"))[0]
    col[q] = mix(col[q], PRINT, white.at(pos[q, 0], pos[q, 2]) * (nrm[q, 1] < -.5))
    q = np.where(is_("plate") & (nrm[:, 1] > .8))[0]
    dec, at = plate_decal()
    v = dec.at(*at(pos[q, 0], pos[q, 2]))
    col[q] = mix(col[q], PRINT, v)
    sx, sz = L.SWITCH
    v = 1 - step(-.2, .2, rect_sd(pos[q, 0], pos[q, 2], sx - 5.5, sx + 5.5, sz - 2.6, sz + 2.6, .5))
    col[q] = mix(col[q], DARK * .5, v)
    h[q] = -.4 * v
    q = np.where(is_("button"))[0]
    col[q] *= (1 + .03 * noise(pos[q], .5, 9))[:, None]

    # ---- sockets
    for x0, z0, cl in [s[:3] for s in L.FRONT_RCA] + list(L.REAR_RCA):
        q = np.where(is_(cl) & (np.hypot(pos[:, 0] - x0, pos[:, 2] - z0) < 4))[0]
        d = np.hypot(pos[q, 0] - x0, pos[q, 2] - z0)
        col[q] = mix(col[q], srgb(150, 150, 146), 1 - step(1.9, 2.0, d))
        col[q] = mix(col[q], DARK, 1 - step(1.6, 1.7, d))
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
        Image.fromarray((np.clip(a, 0, 1) * 255 + .5).astype(np.uint8)).save(os.path.join(HERE, "textures", f"1702_{n}.png"))


main()
