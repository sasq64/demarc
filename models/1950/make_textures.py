"""Paint the 1950 atlas from the triangles and occlusion build_1950.py dumped.
  python3 make_textures.py <workdir>"""

import os
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

sys.dont_write_bytecode = True
import layout as L

HERE = os.path.dirname(os.path.abspath(__file__))
WORK = sys.argv[1]
FONTS = "/usr/share/fonts/"
SANS, SANS_BOLD, BADGE_FONT, LOGO_FONT = (FONTS + f for f in (
    "liberation/LiberationSans-Regular.ttf", "liberation/LiberationSans-Bold.ttf", "liberation/LiberationSans-BoldItalic.ttf", "noto/NotoSans-Bold.ttf"))
SIZE = 4096
srgb = lambda *c: np.array(c, np.float32) / 255

MONO = FONTS + "liberation/LiberationMono-Bold.ttf"
CASE, FRAME, DARK = srgb(214, 210, 195), srgb(164, 163, 155), srgb(17, 16, 15)
BADGE, SHADOW = srgb(146, 148, 147), srgb(70, 66, 58)
PAL = dict(
    groove=(srgb(60, 58, 54), .7, 0), rim=(srgb(34, 36, 36), .4, 0), black=(srgb(17, 17, 18), .45, 0), metal=(srgb(176, 176, 172), .35, .7),
    led=(srgb(30, 110, 40), .15, 0), foot=(CASE * .98, .55, 0), dark=(DARK, .9, 0))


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
    """Masks over the front in (x, z): white and dark print, the badge, the three squares."""
    b = (-150, 150, 46, 90)
    white, dark, badge = (Canvas(*b) for _ in range(3))
    x0, x1, z0, z1 = L.BADGE
    badge.rrect(x0, x1, z0, z1, .4)
    zc = (z0 + z1) / 2
    cbm_logo(white, None, x0 + 3.6, zc, 6.6)
    white.text("Commodore", x0 + 11.6, zc, 4.3, LOGO_FONT, 30.0, .02, anchor="l")
    white.text("1950", x0 + 42.6, zc, 4.6, SANS_BOLD, 18.4, .1, anchor="l")
    lx0, lx1, za, zb = L.LEGEND
    cols = [s[0] for s in L.SQUARES]
    for s, x, z in (("GRA", lx0 + 2.2, za), ("TEXT", lx0 + 2.6, zb), ("A", lx0 + 9.6, za), ("N", lx0 + 9.6, zb), ("64", cols[0], za), ("16", cols[1], za), ("8", cols[2], za)):
        dark.text(s, x, z, 1.35, SANS_BOLD)
    x, z = L.POWER_SIGN
    dark.ring(x, z, 1.75, .3)
    dark.line([(x, z - .95), (x, z + .95)], .32)
    for x in L.DOTS[0]:
        dark.disc(x, L.DOTS[1], .45)
    sq = []
    for x, c in L.SQUARES:
        m = Canvas(*b)
        m.rrect(x - 1.15, x + 1.15, zb - 1.15, zb + 1.15, .1)
        sq.append((m, srgb(*c)))
    return white, dark, badge, sq


def side_decals():
    """The right side's panel in (y, z): grooves, what is raised, the windows."""
    y0, y1, z0, z1 = L.SIDE_PANEL
    b = (y0 - 6, y1 + 6, z0 - 6, z1 + 6)
    groove, raised, win = (Canvas(*b) for _ in range(3))
    r = 7.0
    groove.line([(y0, z0), (y0, z1), (y1 - r, z1)] + [(y1 - r + r * np.sin(a), z1 - r + r * np.cos(a)) for a in np.linspace(0, np.pi / 2, 9)] + [(y1, z0), (y0, z0)], 1.0)
    d0, d1, e0, e1 = L.DOOR
    groove.rrect(d0, d1, e0, e1, 2.0, .9)
    y, z = L.LATCH
    raised.rrect(y - 1.6, y + 1.6, z - 3.2, z + 3.2, .4)
    groove.rrect(y - 2.3, y + 2.3, z - 4.0, z + 4.0, .5, .5)
    for (y, z), s in zip(L.WINDOWS, ("TEXT", "TTL")):
        win.rrect(y - 3.0, y + 3.0, z - 1.5, z + 1.5, .3)
        groove.rrect(y - 4.4, y + 4.4, z - 2.8, z + 2.8, .3, .35)
        groove.rrect(y + 7.0, y + 24.0, z - 2.8, z + 2.8, .3, .35)
        raised.text(s, y + 15.5, z, 2.4, SANS_BOLD)
    return groove, raised, win


def rear_decals():
    """What is moulded into the rear face, in (-x, z)."""
    c = Canvas(-175, 175, 45, 290, 16)
    x, z = L.SWITCH
    c.text("TTL", -x - 15.5, z, 2.6, SANS_BOLD)
    c.text("ANALOG", -x + 20.0, z, 2.6, SANS_BOLD)
    x, z, w, h = L.INLET
    c.text("AC IN", -x, z - h / 2 - 5.0, 2.4, SANS_BOLD)
    return c


def labels():
    """Stickers on the back, in (-x, z): x0, x1, z0, z1, paper, sheet, ink, blue."""
    out = []

    def label(b, paper):
        x0, x1, z0, z1 = b
        p, i, e = (Canvas(x0, x1, z0, z1, 40) for _ in range(3))
        p.rrect(x0 + .1, x1 - .1, z0 + .1, z1 - .1, .8)
        out.append((x0, x1, z0, z1, paper, p, i, e))
        return i, e

    x0, x1, z0, z1 = L.LABELS[0]
    c, _ = label(L.LABELS[0], srgb(198, 224, 219))
    c.rrect(x0 + 1.5, x1 - 1.5, z0 + 1.5, z1 - 1.5, .6, .25)
    cbm_logo(c, None, x0 + 6, z1 - 10.5, 6.0)
    c.text("Commodore", x0 + 14.5, z1 - 10.5, 4.6, LOGO_FONT, 40, .02, anchor="l")
    for i, s in enumerate(("COLOR MONITOR", "MODEL NO.:  1950-B", "POWER RATING:  200-240V~50Hz 0.8A")):
        c.text(s, x0 + 6, z1 - 20.5 - i * 6.6, 2.3, SANS, anchor="l")
    c.text("MADE IN TAIWAN", x0 + 6, z1 - 41.5, 2.3, SANS_BOLD, anchor="l")
    xm = x0 + 92
    c.line([(xm - 4, z0 + 4), (xm - 4, z1 - 4)], .25)
    for i, (a, s) in enumerate((("WARNING:", "SHOCK HAZARD-DO NOT OPEN"), ("PRECAUCION:", "RIESGO DE CHOQUE ELECTRICO, NO ABRIR"), ("AVIS:", "RISQUE DE CHOC ELECTRIQUE NE PAS OUVRIR"))):
        z = z1 - 10.5 - i * 12.5
        c.text(a, xm, z, 3.3, SANS_BOLD, anchor="l")
        w = (29, 40, 18)[i]
        c.text(s, xm + w, z - .3, 2.2, SANS, anchor="l")
    c.text("40A155-409", x1 - 6, z0 + 4.6, 1.4, SANS, anchor="r")

    x0, x1, z0, z1 = L.LABELS[1]
    c, _ = label(L.LABELS[1], srgb(236, 236, 230))
    for i, (s, h) in enumerate((("R314BEFCM", 2.6), ("CW0023117", 2.6), ("OCTOBER 12 1990  0412", 2.4))):
        c.text(s, (x0 + x1) / 2, z1 - 4.2 - i * 5.6, h, MONO)

    x0, x1, z0, z1 = L.LABELS[2]
    c, _ = label(L.LABELS[2], srgb(214, 226, 208))
    for i, s in enumerate(("Bauartzulassung Nds 601/90 Rö", "Die in diesem Gerät entstehende Röntgenstrahlung", "ist ausreichend abgeschirmt (Ortsdosisleistung in 0,1 m",
                           "Abstand weniger als 1.0 uSv/h.)-Beschleunigungsspannung", "maximal 24.0 kV.")):
        c.text(s, x0 + 3, z1 - 4.0 - i * 4.4, 1.75, SANS, anchor="l")
    c.text("40A575-32", x1 - 4, z0 + 2.6, 1.2, SANS, anchor="r")
    return out


def within(x, a, b, soft=.15):
    return step(a - soft, a + soft, x) * (1 - step(b - soft, b + soft, x))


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
    aoe[is_("groove") | is_("foot") | is_("panel")] = .1
    for n, (c, r, m) in PAL.items():
        k = is_(n)
        col[k], rough[k], metal[k] = c, r, m

    # ---- plastics
    k = np.where(is_("case") | is_("label") | is_("panel") | is_("frame") | is_("foot"))[0]
    p, n, m = pos[k], nrm[k], mat[k]
    x, y, z = p.T
    fr, case = m == mats.index("frame"), m == mats.index("case")
    c = np.where(fr[:, None], FRAME, CASE).astype(np.float32)
    c[m == mats.index("panel")] *= .97
    blot = noise(p, 45, 3) + .5 * noise(p, 14, 4)
    fine = .6 * noise(p, .5, 1) + .4 * noise(p, .27, 2)
    coarse = .7 * noise(p, 1.3, 5) + .4 * noise(p, .6, 6)
    rear = step(L.BAND_D - 2, L.BAND_D + 2, y) * ~fr
    c *= (1 + .01 * blot + .012 * fine + .012 * coarse * rear)[:, None]
    hh = fine * .012 * (1 - rear) + coarse * .03 * rear
    r = .5 + .03 * blot + .05 * fine + .05 * fr

    # The seam around the front shell, and the groove over the lower strip
    y0_, y1_, z0_, z1_ = L.SIDE_PANEL
    sm = np.maximum(line(y - L.FRONT_D, .6), line(y - L.MID_D, .6) * ~((n[:, 0] > .8) & (z > z0_) & (z < z1_))) * case
    front = case & (n[:, 1] < -.5) & (y < 14)
    g = line(z - L.LIP_Z, 1.0) * front
    bx0, bx1, bz0, bz1 = L.BUTTON
    for v, k_ in ((sm, .85), (g, .6)):
        hh -= .45 * v
        c = mix(c, SHADOW, k_ * v)

    # ---- the front's print
    q = np.where(front)[0]
    white, dark, badge, sq = front_decals()
    X, Z = x[q], z[q]
    a = badge.at(X, Z)
    c[q] = mix(c[q], BADGE * (1 + .02 * fine[q])[:, None], a)
    e = np.clip(badge.at(X, Z, .25) - a, 0, 1)
    c[q] *= (1 - .5 * e)[:, None]
    hh[q] = hh[q] * (1 - .7 * a) - .08 * a
    r[q] = r[q] * (1 - a) + .42 * a
    c[q] = mix(c[q], srgb(240, 240, 236), white.at(X, Z))
    v = dark.at(X, Z)
    c[q] = mix(c[q], srgb(70, 70, 72), v)
    hole = np.zeros_like(v)
    for dx in L.DOTS[0]:
        hole = np.maximum(hole, np.hypot(X - dx, Z - L.DOTS[1]) < .6)
    hh[q] -= .3 * v * hole
    c[q] = mix(c[q], DARK, v * hole)
    for mk, cc in sq:
        c[q] = mix(c[q], cc, mk.at(X, Z))
    sx = L.SQUARES[0][0]
    c[q] = mix(c[q], srgb(236, 236, 232), line(X - sx, .9, .08) * line(Z - L.LEGEND[3], .9, .08))

    # ---- the right side's panel
    q = np.where(case & (n[:, 0] > .8) & (y < L.BAND_D))[0]
    groove, raised, win = side_decals()
    Y, Z = y[q], z[q]
    v = groove.at(Y, Z, .04)
    hh[q] -= .4 * v
    c[q] = mix(c[q], SHADOW, .8 * v)
    v = raised.at(Y, Z, .05)
    hh[q] += .35 * v
    e = np.clip(raised.at(Y, Z, .25) - raised.at(Y, Z), 0, 1)
    c[q] *= (1 - .55 * e + .03 * v)[:, None]
    v = win.at(Y, Z)
    c[q] = mix(c[q], srgb(26, 84, 62), v)
    hh[q] -= .3 * v
    r[q] = r[q] * (1 - v) + .2 * v

    # ---- the holes on top, the slots before them, the two clips
    hw, y0, y1, pitch = L.GRID
    top = case & (n[:, 2] > .5) & (y > L.BAND_D + 1)
    ins = within(x, -hw, hw) * within(y, y0, y1)
    u, v = (x + 500 * pitch) % pitch - pitch / 2, (y - y0) % pitch - pitch / 2
    holes = line(u, 2.1, .2) * line(v, 2.1, .2) * ins * top
    slots = line((x + 500 * 7.0) % 7.0 - 3.5, 3.0, .2) * within(y, L.COLLAR[1] + .8, L.SLOPE[1] + 5.5) * within(x, -110, 110) * case * (z > 310)
    for cx in (-L.CLIPS[0], L.CLIPS[0]):
        d = np.maximum(np.abs(x - cx) - 6.5, np.abs(y - L.CLIPS[1]) - 5.0)
        cl = top * line(d, 1.0, .2)
        hh -= .4 * cl
        c = mix(c, SHADOW, .8 * cl)
        inn = top * (d < -.6)
        hh += .25 * inn
    for v_, k_ in ((holes, .75), (slots, .55)):
        c = mix(c, DARK * 1.3, k_ * v_)
        hh -= .7 * v_
        r = r * (1 - v_) + .8 * v_

    # ---- the rear face
    back = case & (n[:, 1] > .8) & (y > L.DEPTH - 1)
    q = np.where(back)[0]
    X, Z = x[q], z[q]
    relief = rear_decals()
    v = relief.at(-X, Z, .06)
    hh[q] += .4 * v
    e = np.clip(relief.at(-X, Z, .3) - relief.at(-X, Z), 0, 1)
    c[q] *= (1 - .7 * e + .04 * v)[:, None]
    for sx, sz in L.SCREWS:
        screw(c, hh, r, q, X - sx, Z - sz)
    q = np.where((m == mats.index("panel")) & (n[:, 1] > .8))[0]
    sx, sz = L.GROMMET[0], L.GROMMET[1] + 11.5
    screw(c, hh, r, q, x[q] - sx, z[q] - sz, 0)

    # ---- stickers
    lab = m == mats.index("label")
    for x0, x1, z0, z1, paper, sheet, ink, _ in labels():
        q = lab & (-x > x0 - 1) & (-x < x1 + 1) & (z > z0 - 1) & (z < z1 + 1)
        a, b = sheet.at(-x[q], z[q]), ink.at(-x[q], z[q])
        c[q] = mix(mix(c[q], paper * (1 + .015 * blot[q])[:, None], a), srgb(40, 44, 46), b)
        r[q] = r[q] * (1 - a) + .4 * a
        hh[q] = hh[q] * (1 - .8 * a) + .08 * a
    col[k], rough[k], h[k] = c, r, hh

    # ---- the inlet's pins and the switch's slot
    ix, iz, _, _ = L.INLET
    k = np.where(is_("black") & (nrm[:, 1] > .8) & (np.abs(pos[:, 0] - ix) < 14))[0]
    dx, dz = pos[k, 0] - ix, pos[k, 2] - iz
    v = np.maximum(np.maximum(line(dx, 2.0) * line(dz - 6.5, 6.0), line(dx - 5.0, 2.0) * line(dz + 3.5, 6.0)), line(dx + 5.0, 2.0) * line(dz + 3.5, 6.0))
    col[k] = mix(col[k], srgb(170, 166, 150), v)
    rough[k] = rough[k] * (1 - v) + .3 * v
    return col, rough, metal, h, aoe


def screw(c, hh, r, q, dx, dz, sunk=1):
    d = np.hypot(dx, dz)
    well = (1 - step(4.0, 4.4, d)) * sunk
    head = 1 - step(2.9, 3.1, d)
    cross = np.maximum(line(dx, .8) * (np.abs(dz) < 2.0), line(dz, .8) * (np.abs(dx) < 2.0))
    c[q] = mix(c[q], SHADOW, .7 * well)
    c[q] = mix(c[q], srgb(150, 150, 146), head)
    c[q] = mix(c[q], srgb(40, 40, 40), head * cross)
    hh[q] += -.6 * well + .25 * head - .3 * head * cross
    r[q] = r[q] * (1 - head) + .35 * head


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
        Image.fromarray((np.clip(a, 0, 1) * 255 + .5).astype(np.uint8)).save(os.path.join(HERE, "textures", f"1950_{n}.png"))


main()
