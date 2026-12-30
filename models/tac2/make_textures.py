"""Paint the joystick's atlas from the triangles and occlusion build_tac2.py dumped.
  python3 make_textures.py <workdir>"""

import os
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

sys.dont_write_bytecode = True
import layout as L

HERE = os.path.dirname(os.path.abspath(__file__))
WORK = sys.argv[1]
SANS = "/usr/share/fonts/liberation/LiberationSans-Bold.ttf"
SERIF = "/usr/share/fonts/liberation/LiberationSerif-BoldItalic.ttf"
SIZE = 2048
srgb = lambda *c: np.array(c, np.float32) / 255

CASE, ALU, INK, RED = srgb(224, 218, 200), srgb(203, 205, 208), srgb(22, 22, 24), srgb(206, 44, 30)
PAL = dict(case=(CASE, .5, 0), bezel=(CASE, .5, 0), under=(CASE * .985, .55, 0), step=(CASE * .6, .8, 0), dark=(srgb(18, 17, 16), .9, 0),
           plate=(ALU, .34, 1), boot=(srgb(17, 17, 17), .55, 0), neck=(srgb(15, 15, 16), .3, 0), ball=(srgb(14, 14, 15), .1, 0),
           shaft=(srgb(166, 167, 166), .2, 1), button=(srgb(233, 82, 28), .3, 0), foot=(srgb(30, 30, 30), .85, 0))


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


def rrect(x, y, h, r):
    """Distance to a rounded square about the origin, below 0 inside."""
    qx, qy = np.abs(x) - h + r, np.abs(y) - h + r
    return np.hypot(np.maximum(qx, 0), np.maximum(qy, 0)) + np.minimum(np.maximum(qx, qy), 0) - r


TAC = (-12.2, 10.4, -28.3, -21.8)  # the name on the plate: x0, x1, y0, y1
SMALL = (-16.2, 14.9, -31.2)  # the line under it: x0, x1, its middle


def name():
    """TAC-2 in square letters; the stripes are put in when it is painted."""
    x0, x1, y0, y1 = TAC
    c = Canvas(x0 - 1, x1 + 1, y0 - 1, y1 + 1)
    w, g, dash, t = 4.7, 1.0, 2.4, 1.55
    k = (x1 - x0) / (4 * w + dash + 4 * g)
    w, g, dash, t = w * k, g * k, dash * k, t * k
    ym = (y0 + y1) / 2

    def bar(a, b, lo, hi):
        c.poly([(a, lo), (b, lo), (b, hi), (a, hi)])

    x = x0
    bar(x, x + w, y1 - t, y1)
    bar(x + w / 2 - t / 2, x + w / 2 + t / 2, y0, y1)
    x += w + g
    bar(x, x + t, y0, y1 - t * .6)
    bar(x + w - t, x + w, y0, y1 - t * .6)
    c.poly([(x, y1 - t * .6), (x + t * .6, y1), (x + w - t * .6, y1), (x + w, y1 - t * .6)])
    bar(x, x + w, ym - t * .9, ym + t * .1)
    x += w + g
    bar(x, x + t, y0, y1)
    bar(x, x + w, y1 - t, y1)
    bar(x, x + w, y0, y0 + t)
    x += w + g
    bar(x, x + dash, ym - t / 2, ym + t / 2)
    x += dash + g
    bar(x, x + w, y1 - t, y1)
    bar(x + w - t, x + w, ym - t / 2, y1)
    bar(x, x + w, ym - t / 2, ym + t / 2)
    bar(x, x + t, y0, ym + t / 2)
    bar(x, x + w, y0, y0 + t)
    return c


def small():
    x0, x1, y = SMALL
    c = Canvas(x0 - 1, x1 + 1.5, y - 1.5, y + 1.5, 48)
    c.text("Totally Accurate Controller", (x0 + x1) / 2, y, 1.45, width=x1 - x0)
    c.text("TM", x1 + .75, y + .45, .5, width=1.0)
    return c


def logo():
    """Suncom's oval, raised from the case; about its own middle."""
    a, b = L.LOGO[2:]
    c = Canvas(-a - 1, a + 1, -b - 1, b + 1)
    c.rrect(-a, a, -b, b, b, .55)
    sx, sy, r = -a + 4.7, -1.5, 3.3
    sun = Canvas(-a - 1, a + 1, -b - 1, b + 1)
    sun.disc(sx, sy, r)
    sun.poly([(sx - r - 1, sy), (sx + r + 1, sy), (sx + r + 1, sy - r - 1), (sx - r - 1, sy - r - 1)], 0)
    for i, w in enumerate((3.5, 2.9, 2.1)):
        sun.poly([(sx - w, sy - .45 - i * .85), (sx + w, sy - .45 - i * .85), (sx + w, sy - .9 - i * .85), (sx - w, sy - .9 - i * .85)])
    c.im.paste(255, (0, 0), sun.im)
    c.d = ImageDraw.Draw(c.im)
    c.text("Suncom", 2.9, -.1, 4.0, font=SERIF, width=17.2)
    return c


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
    aoe[is_("ball") | is_("neck") | is_("boot") | is_("step") | is_("foot")] = .15
    x, y, z = pos.T
    r = np.hypot(x, y)

    # The plate lies in the top
    bx, by = L.BUTTON
    off = np.minimum(np.hypot(x - bx, y - by), np.hypot(x + bx, y - by)) - L.BEZEL_R
    edge = np.maximum(rrect(x, y, L.PLATE, L.PLATE_R), .3 - off)
    flat = (is_("case") | is_("plate")) & (z > L.H - .02)
    plate = is_("plate") | (flat & (edge < 0))
    col[plate], rough[plate], metal[plate] = PAL["plate"]
    k = flat & (off > 0)
    seam = line(edge[k], .34, .1)
    col[k] *= (1 - .55 * seam)[:, None]
    rough[k] += .3 * seam
    h[k] -= .12 * seam

    # Plastic: a fine even grain
    k = (is_("case") | is_("bezel") | is_("under")) & ~plate
    p = pos[k]
    blot = noise(p, 34, 3) + .5 * noise(p, 10, 4)
    fine = .6 * noise(p, .42, 1) + .5 * noise(p, .24, 2)
    col[k] *= (1 + .01 * blot + .012 * fine)[:, None]
    h[k] += fine * .007
    rough[k] += .025 * blot + .04 * fine
    k = is_("button")
    col[k] *= (1 + .012 * noise(pos[k], 6, 8))[:, None]

    # Brushed aluminium, the strokes along x
    k = np.where(plate)[0]
    q = pos[k] * np.array([1 / 26, 1 / .16, 1 / .16], np.float32)
    s = .6 * noise(q, 1, 5) + .4 * noise(q * np.array([1.9, 2.3, 2.3], np.float32), 1, 6)
    col[k] *= (1 + .055 * s + .03 * noise(pos[k], 16, 7))[:, None]
    col[k] *= (.86 + .14 * np.clip(nrm[k, 2], 0, 1))[:, None]
    rough[k] += .07 * s
    h[k] += .003 * s

    # Still metal: minimarc knows it by vertex, and would make the plate around it dark
    def ink(k, v, c=INK):
        col[k] = mix(col[k], c, v)
        rough[k] = rough[k] * (1 - v) + .45 * v

    # The eight marks around the dome: a T with a red stripe, its foot outwards
    k = np.where(is_("plate"))[0]
    a = np.arctan2(y[k], x[k])
    d = (a + np.pi / 8) % (np.pi / 4) - np.pi / 8
    u, rr = r[k] * d, r[k]
    r0, r1 = L.MARKS
    rb = r1 - 2.5
    radial = lambda lo, hi: step(lo - .08, lo + .08, rr) * (1 - step(hi - .08, hi + .08, rr))
    black = np.maximum(line(u, 4.9) * radial(r0, rb + .1), line(d * r1, 12.0, .1) * radial(rb, r1))
    ink(k, black)
    ink(k, line(u, 1.7) * radial(r0 + .1, rb), RED)

    # Dashes on the plate that point away from the user
    k = np.where(plate & (y > 0) & (np.abs(x) < 4))[0]
    a0, a1 = L.ARROW
    yy = y[k]
    ink(k, line(x[k], 4.6) * step(a0 - .08, a0 + .08, yy) * (1 - step(a1 - .08, a1 + .08, yy)))
    n = 3
    pitch = (a1 - a0 - .7) / n
    dash = sum(line(yy - (a0 + .35 + pitch * (i + .5)), pitch - .7, .08) for i in range(n))
    ink(k, line(x[k], 2.9) * np.clip(dash, 0, 1), RED)

    # The name, striped: thin strokes at the top, whole at the bottom
    k = np.where(plate & (y < -20))[0]
    x0, x1, y0, y1 = TAC
    up = (y[k] - y0) / (y1 - y0)
    period = (y1 - y0) / 11
    part = np.clip(1.0 - .62 * up, .42, .9)
    ph = ((y[k] - y0) / period) % 1
    stripes = step(0, .12, ph) * (1 - step(part - .06, part + .06, ph))
    ink(k, name().at(x[k], y[k], .02) * stripes)
    ink(k, small().at(x[k], y[k]))

    # Suncom's mark, raised from the case in front of the plate
    lx, ly = L.LOGO[:2]
    k = np.where(is_("case") & (nrm[:, 2] > .2) & (np.abs(x - lx) < L.LOGO[2] + 1) & (np.abs(y - ly) < L.LOGO[3] + 1))[0]
    c = logo()
    up, wide = c.at(x[k] - lx, y[k] - ly, .03), c.at(x[k] - lx, y[k] - ly, .16)
    h[k] += .22 * up
    col[k] *= (1 + .05 * up - .3 * np.clip(wide - up, 0, 1))[:, None]

    # The shaft, turned steel: bands along it as a round bar shows them, fine rings around it
    k = np.where(is_("shaft"))[0]
    a = np.arctan2(y[k], x[k])
    band = .13 * np.cos(2 * a + .7) + .07 * np.cos(5 * a + 2.1) + .04 * np.cos(9 * a)
    ring = noise(np.stack([z[k] * 0, z[k] * 0, z[k]], 1), .13, 11)
    col[k] *= (1 + band + .035 * ring)[:, None]
    rough[k] += .05 * ring
    h[k] += .002 * ring

    # The screws underneath
    k = np.where(is_("under") & (nrm[:, 2] < -.9))[0]
    for sx, sy in L.SCREWS:
        d = np.hypot(x[k] - sx, y[k] - sy)
        hole = 1 - step(2.3, 2.6, d)
        col[k] = mix(col[k], srgb(26, 25, 24), hole)
        col[k] *= (1 - .25 * line(d - 3.3, .5))[:, None]
        h[k] -= .5 * hole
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
        Image.fromarray((np.clip(a, 0, 1) * 255 + .5).astype(np.uint8)).save(os.path.join(HERE, "textures", f"tac2_{n}.png"))


main()
