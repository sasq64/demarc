"""Paint the mouse's atlas from the triangles and occlusion build_a1352.py dumped.
  python3 make_textures.py <workdir>"""

import os
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

import layout as L

HERE = os.path.dirname(os.path.abspath(__file__))
WORK = sys.argv[1]
SANS = "/usr/share/fonts/liberation/LiberationSans-Regular.ttf"
SIZE = 2048
srgb = lambda *c: np.array(c, np.float32) / 255

CASE, BUTTON, INK = srgb(205, 201, 189), srgb(168, 162, 151), srgb(26, 26, 28)
PAL = dict(case=(CASE, .52, 0), under=(CASE * .985, .52, 0), groove=(CASE * .62, .8, 0), button=(BUTTON, .47, 0), dark=(srgb(20, 19, 18), .9, 0),
           port=(srgb(140, 135, 122), .6, 0), pad=(srgb(233, 231, 220), .35, 0), ball=(srgb(72, 74, 74), .75, 0), screw=(srgb(150, 150, 146), .35, .8))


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


def commodore(c, x0, x1, y0, h, rise):
    """The wide word mark, drawn as strokes: x0 to x1, h high from y0 on."""
    s = h * .3  # the stroke
    w = dict(c=1.42, o=1.5, m=2.05, d=1.5, r=.98, e=1.46)
    gap = .16
    total = sum(w[ch] for ch in "commodore") + gap * 8
    k = (x1 - x0) / total
    x, y1 = x0, y0 + h
    for ch in "commodore":
        a, b = x, x + w[ch] * k
        t = s * 1.12  # upright strokes are a little heavier
        ym = (y0 + y1) / 2
        if ch in "code":
            c.rrect(a, b, y0, y1, h * .42)
            c.d.rounded_rectangle((*c.p(a + t, y1 - s), *c.p(b - t, y0 + s)), h * .16 * c.D, fill=0)
        if ch == "c":
            c.poly([(b - t - .02, y0 + h * .36), (b + .05, y0 + h * .36), (b + .05, y1 - h * .36), (b - t - .02, y1 - h * .36)], 0)
        elif ch == "d":
            c.poly([(b - t, y0), (b, y0), (b, y1 + rise), (b - t, y1 + rise)])
        elif ch == "e":
            c.poly([(b - t - .02, y0 + h * .27), (b + .05, y0 + h * .27), (b + .05, ym - s * .32), (b - t - .02, ym - s * .32)], 0)
            c.poly([(a + t * .5, ym - s * .36), (b, ym - s * .36), (b, ym + s * .36), (a + t * .5, ym + s * .36)])
        elif ch == "m":
            c.rrect(a, b, y0 - h, y1, h * .36)
            c.poly([(a - .1, y0 - h - .1), (b + .1, y0 - h - .1), (b + .1, y0), (a - .1, y0)], 0)
            mid = (a + b) / 2
            for p, q in ((a + t, mid - t / 2), (mid + t / 2, b - t)):
                c.poly([(p, y0 - .05), (q, y0 - .05), (q, y1 - s), (p, y1 - s)], 0)
        elif ch == "r":
            c.rrect(a, b + h, y0 - h, y1, h * .36)
            c.poly([(a - .1, y0 - h - .1), (b + h + .1, y0 - h - .1), (b + h + .1, y0), (a - .1, y0)], 0)
            c.poly([(a + t, y0 - .05), (b + h + .1, y0 - .05), (b + h + .1, y1 - s), (a + t, y1 - s)], 0)
            c.poly([(b, y0 - .05), (b + h + .1, y0 - .05), (b + h + .1, y1 + .05), (b, y1 + .05)], 0)
        x = b + gap * k


def label():
    c = Canvas(-L.LABEL[0], L.LABEL[0], *L.LABEL[1:], 64)
    # The word first: what it rubs out must not take the rest along
    commodore(c, -17.4, 11.6, 20.0, 2.0, .65)
    cbm_logo(c, None, -23.1, 21.05, 4.0)
    c.text("A", -22.9, 15.9, 2.75, SANS, 2.6, 0, anchor="l")
    for i, d in enumerate("14052387"):
        c.text(d, -16.7 + i * 2.72, 15.9, 2.75, SANS, None, 0)
    c.text("MADE IN MALAYSIA", 11.2, 11.85, 1.7, SANS, 22.6, 0)
    return c


def lid():
    """Raised and sunk marks around the ball, by place from its middle."""
    up, dn = Canvas(-26, 26, -26, 26, 40), Canvas(-26, 26, -26, 26, 40)
    r = (L.RING_R + L.DISC_R) / 2
    up.ring(0, r, .95, .32)
    a = np.radians(44)
    x, y = r * np.sin(a), r * np.cos(a)
    q = [(x + .95 * np.cos(t), y + .95 * np.sin(t)) for t in np.radians(np.linspace(50, 310, 24))]
    up.line(q, .32)
    # Closed: the arrow is at C
    a = np.radians(45)
    o, s = np.array((np.sin(a), np.cos(a))), np.array((np.cos(a), -np.sin(a)))
    r = 16.4
    q = [o * (r + 1.3), o * (r - 1.2) + s * 1.1, o * (r - 1.2) - s * 1.1]
    dn.line([tuple(p) for p in q + q[:2]], .3)
    return up, dn


def grips(x, y):
    """How far down: two sunk fields with ribs."""
    r = np.hypot(x, y)
    e = np.maximum(np.maximum(np.abs(y) - 7.0, r - 17.4), 9.1 - r)
    field = 1 - step(-.2, .12, e)
    inner = 1 - step(-.75, -.45, e)
    rib = inner * (.5 + .5 * np.cos(2 * np.pi * y / 1.2))
    return field, rib


def box(x, y, x0, x1, y0, y1):
    """Below 0 inside."""
    return np.maximum(np.abs(x - (x0 + x1) / 2) - (x1 - x0) / 2, np.abs(y - (y0 + y1) / 2) - (y1 - y0) / 2)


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
    aoe = np.full(N, .4, np.float32)  # how much occlusion darkens the colour
    is_ = lambda n: mat == mats.index(n)
    for n, (c, r, m) in PAL.items():
        k = is_(n)
        col[k], rough[k], metal[k] = c, r, m
    aoe[is_("ball") | is_("screw") | is_("groove")] = .15

    # Plastic: a fine even grain
    k = is_("case") | is_("under") | is_("button") | is_("port")
    p = pos[k]
    blot = noise(p, 30, 3) + .5 * noise(p, 9, 4)
    fine = .6 * noise(p, .42, 1) + .5 * noise(p, .24, 2)
    b = is_("button")[k]
    col[k] *= (1 + .009 * blot + (.012 + .008 * b) * fine)[:, None]
    h[k] = fine * (.007 + .004 * b)
    rough[k] += .025 * blot + .04 * fine

    # Underneath, all by place as seen from below
    k = np.where(is_("under") & (nrm[:, 2] < -.9))[0]
    x, y = -pos[k, 0], pos[k, 1]
    deep = pos[k, 2] - np.array([L.floor(v) for v in y], np.float32)
    flat = np.abs(deep) < .08
    hw, y0, y1 = L.LABEL
    e = box(x, y, -hw, hw, y0, y1)
    q = flat & (e < 1)
    sunk = 1 - step(-.12, .12, e[q])
    h[k[q]] += -.35 * sunk
    paper = 1 - step(-.12, .0, box(x[q], y[q], -hw + .35, hw - 1.0, y0 + .35, y1 - .35))
    col[k[q]] = mix(col[k[q]], srgb(206, 204, 193), paper)
    rough[k[q]] = rough[k[q]] * (1 - paper) + .3 * paper
    h[k[q]] += .08 * paper
    ink = label().at(x[q], y[q])
    col[k[q]] = mix(col[k[q]], INK, ink)
    col[k[q]] *= (1 - .3 * line(e[q], .3))[:, None]

    q = (deep < -L.BOSS + .12) & (deep > -L.BOSS - .12) & (np.hypot(x - L.RING[0], y - L.RING[1]) < 27)
    u, v = x[q] - L.RING[0], y[q] - L.RING[1]
    up, dn = lid()
    a, d = up.at(u, v, .05), dn.at(u, v, .05)
    field, rib = grips(u, v)
    on = np.hypot(u, v) < L.DISC_R
    field, rib = field * on, rib * on
    h[k[q]] += .3 * a - .25 * d - .32 * field + .3 * rib
    edge = np.clip(up.at(u, v, .22) - up.at(u, v), 0, 1) * .5 + .28 * d + .13 * field * (1 - rib)
    col[k[q]] *= (1 - edge)[:, None]

    # The screws' crosses
    k = np.where(is_("screw"))[0]
    x, y = -pos[k, 0], pos[k, 1] - L.SCREW_Y
    x = x - np.sign(x) * L.SCREWS[1]
    r = np.hypot(x, y)
    a = np.radians(28)
    x, y = x * np.cos(a) - y * np.sin(a), x * np.sin(a) + y * np.cos(a)
    v = np.maximum(line(x, .65), line(y, .65)) * (1 - step(1.5, 1.7, r)) * (nrm[k, 2] < -.8)
    col[k] = mix(col[k], srgb(24, 24, 24), v)
    metal[k] *= 1 - v
    h[k] -= .3 * v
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
    nm /= np.linalg.norm(nm, axis=-1, keepdims=True)

    ao = np.load(os.path.join(WORK, "ao.npy"))[::-1]
    ao4 = np.asarray(Image.fromarray(ao).resize((SIZE, SIZE), Image.BILINEAR))
    C = full(col) * (np.clip(ao4, 0, 1) ** full(aoe))[..., None]
    orm = np.stack([ao, half(full(rough)), half(full(metal))], -1)
    C = fill(C, dilate(mask.astype(np.float32), mask, 10) > 0)
    for a, n in ((C, "basecolor"), (orm, "orm"), (nm * .5 + .5, "normal")):
        Image.fromarray((np.clip(a, 0, 1) * 255 + .5).astype(np.uint8)).save(os.path.join(HERE, "textures", f"a1352_{n}.png"))


main()
