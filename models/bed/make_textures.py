"""Paint the bed's atlas around the maps build_bed.py baked.
  python3 make_textures.py <workdir>"""

import json
import os
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

import layout as L

HERE = os.path.dirname(os.path.abspath(__file__))
WORK = sys.argv[1]
T = L.TEX
rng = np.random.default_rng(1984)
srgb = lambda *c: np.array(c, np.float32) / 255

NAVY, RED, CREAM, YELLOW, TEAL = srgb(34, 52, 112), srgb(196, 44, 40), srgb(236, 230, 214), srgb(232, 184, 40), srgb(22, 128, 132)
SHEET = srgb(214, 222, 228)
PINE, PINE_LATE, KNOT = srgb(226, 166, 84), srgb(184, 112, 44), srgb(96, 52, 24)
# width in cm, colour; repeated along the duvet
STRIPES = ((13, NAVY), (2.5, CREAM), (5, RED), (2.5, CREAM), (2, NAVY), (9, CREAM), (1.5, YELLOW), (2.5, CREAM), (6, TEAL), (2.5, CREAM), (1.5, RED), (6, CREAM))


def noise(h, w, cell, seed=None):
    """Smooth noise in -1..1 with features about cell pixels wide."""
    r = np.random.default_rng(seed) if seed is not None else rng
    cy, cx = (cell, cell) if np.isscalar(cell) else cell
    g = r.uniform(-1, 1, (max(2, int(h / cy) + 2), max(2, int(w / cx) + 2))).astype(np.float32)
    im = Image.fromarray(g).resize((int(g.shape[1] * cx), int(g.shape[0] * cy)), Image.BICUBIC)
    return np.asarray(im)[:h, :w]


def fbm(h, w, cell, octaves=4, seed=None):
    cy, cx = (cell, cell) if np.isscalar(cell) else cell
    return sum(noise(h, w, (max(1.5, cy / 2 ** o), max(1.5, cx / 2 ** o)), None if seed is None else seed + o) / 2 ** o for o in range(octaves))


def stripes(coord_cm):
    """Colour of the stripe pattern at each coordinate."""
    edges = np.cumsum([s[0] for s in STRIPES])
    t = coord_cm % edges[-1]
    idx = np.searchsorted(edges, t, side="right").clip(0, len(STRIPES) - 1)
    return np.array([s[1] for s in STRIPES], np.float32)[idx]


def memphis(w, h, px_cm):
    """Small triangles, squiggles and dots on cream."""
    s = 3
    im = Image.new("RGB", (w * s, h * s), tuple(int(v * 255) for v in CREAM))
    d = ImageDraw.Draw(im)
    r = np.random.default_rng(7)
    cols = [tuple(int(v * 255) for v in c) for c in (NAVY, RED, YELLOW, TEAL, NAVY)]
    step = 6.5 * px_cm * s
    for j in range(-1, int(h * s / step) + 2):
        for i in range(-1, int(w * s / step) + 2):
            x, y = (i + 0.5 + r.uniform(-.25, .25) + 0.5 * (j % 2)) * step, (j + 0.5 + r.uniform(-.25, .25)) * step
            c, k, a = cols[r.integers(len(cols))], r.integers(4), r.uniform(0, 2 * np.pi)
            u = px_cm * s
            if k == 0:
                pts = [(x + 1.9 * u * np.cos(a + q), y + 1.9 * u * np.sin(a + q)) for q in (0, 2.1, 4.2)]
                d.polygon(pts, fill=c)
            elif k == 1:
                pts = [(x + (q - 2) * 1.1 * u * np.cos(a) - (q % 2 - .5) * 1.6 * u * np.sin(a), y + (q - 2) * 1.1 * u * np.sin(a) + (q % 2 - .5) * 1.6 * u * np.cos(a)) for q in range(5)]
                d.line(pts, fill=c, width=int(.55 * u), joint="curve")
            elif k == 2:
                d.ellipse((x - 1.1 * u, y - 1.1 * u, x + 1.1 * u, y + 1.1 * u), fill=c)
            else:
                e = 1.5 * u
                d.line([(x - e * np.cos(a), y - e * np.sin(a)), (x + e * np.cos(a), y + e * np.sin(a))], fill=c, width=int(.6 * u))
                d.line([(x + e * np.sin(a), y - e * np.cos(a)), (x - e * np.sin(a), y + e * np.cos(a))], fill=c, width=int(.6 * u))
    return np.asarray(im.resize((w, h), Image.LANCZOS), np.float32) / 255


def border_dist(h, w):
    y, x = np.mgrid[0:h, 0:w]
    return np.minimum(np.minimum(x, w - 1 - x), np.minimum(y, h - 1 - y)).astype(np.float32)


def cloth_height(h, w, px_cm, seed, gather=0.0):
    """Wrinkles as a height in cm: long soft creases, small crumples, and gathers along the seam."""
    c = px_cm
    hgt = 0.22 * fbm(h, w, (14 * c, 5 * c), 3, seed) + 0.18 * fbm(h, w, (4 * c, 11 * c), 3, seed + 10)
    for k, (cell, amp) in enumerate((((9 * c, 5 * c), 0.28), ((3 * c, 6 * c), 0.13), ((2.2 * c, 2.2 * c), 0.05))):
        ridge = 1 - np.abs(fbm(h, w, cell, 3, seed + 20 + k))
        hgt += amp * ridge ** 4 * (0.4 + 0.6 * (noise(h, w, 25 * c, seed + 50 + k) > -0.2))
    hgt += 0.02 * fbm(h, w, 1.2 * c, 2, seed + 30)
    if gather:
        d = border_dist(h, w) / c
        y, x = np.mgrid[0:h, 0:w]
        along = np.where(np.minimum(x, w - 1 - x) < np.minimum(y, h - 1 - y), y, x) / c
        wob = noise(h, w, 6 * c, seed + 40)
        hgt += gather * np.sin(along * 2.6 + 4 * wob) * np.exp(-d / 4.0) * (0.5 + 0.5 * noise(h, w, 9 * c, seed + 41))
    return hgt


def weave(h, w):
    y, x = np.mgrid[0:h, 0:w]
    return 0.4 * ((x + y) % 2 * 2 - 1) + rng.normal(0, 0.5, (h, w)).astype(np.float32)


def slopes(hgt, px_cm):
    """Tangent-space x and y of a height in cm; image y runs down, V up."""
    gy, gx = np.gradient(hgt)
    return -gx * px_cm, gy * px_cm


def wood(h, w, px, seed, end=False):
    """A piece of pine, grain along x. Returns colour, roughness and height."""
    r = np.random.default_rng(seed)
    y, x = np.mgrid[0:h, 0:w].astype(np.float32)
    xm, ym = x / px + r.uniform(0, 50), y / px + r.uniform(0, 50)
    pm = px / 100  # pixels per cm
    if end:
        cx, cy = r.uniform(-.03, .07), r.uniform(-.08, -.03)
        t = np.hypot(xm - xm.min() - cx, ym - ym.min() - cy) * 260
        knots = np.zeros((h, w), np.float32)
    else:
        warp = 0.9 * noise(h, w, (5 * pm, 60 * pm), seed) + 0.25 * noise(h, w, (1.5 * pm, 14 * pm), seed + 1)
        stave = np.floor((y / px + r.uniform(0, 0.09)) / 0.092)
        so = r.uniform(0, 1, 64)[stave.astype(int) % 64]
        t = (ym + so * 3) * (110 + 80 * so) + warp * 2.2
        knots = np.zeros((h, w), np.float32)
        n = r.poisson(w * h / px / px * 16)
        for _ in range(n):
            kx, ky, kr = r.uniform(0, w), r.uniform(0, h), r.uniform(0.004, 0.011) * px
            dx, dy = (x - kx) / 2.2, y - ky
            q = np.hypot(dx, dy) / kr
            t += 5.0 * np.exp(-(q / 2.2) ** 2) * np.sign(dy + 1e-3) * (1 - np.exp(-q * q))
            knots = np.maximum(knots, np.clip(1.25 - np.hypot((x - kx) / 1.25, dy) / kr, 0, 1) ** 0.6)
    f = t - np.floor(t)
    late = np.clip((f - 0.55) / 0.35, 0, 1) * np.clip((1 - f) / 0.06, 0, 1)
    band = 0.5 + 0.5 * noise(h, w, (9 * pm, 200 * pm), seed + 2)
    late *= 0.55 + 0.45 * band
    col = PINE[None, None] * (1 - late[..., None]) + PINE_LATE[None, None] * late[..., None]
    col *= (1 + 0.06 * noise(h, w, (12 * pm, 90 * pm), seed + 3) + r.uniform(-.04, .04))[..., None]
    if not end:
        col *= (0.94 + 0.12 * so)[..., None]
    fine = np.asarray(Image.fromarray(r.normal(0, 1, (h, max(2, w // 12))).astype(np.float32)).resize((w, h), Image.BILINEAR))
    col *= (1 + 0.025 * fine)[..., None]
    if end:
        col *= 0.8
    col = col * (1 - knots[..., None]) + KNOT[None, None] * (0.75 + 0.25 * late[..., None]) * knots[..., None]
    rough = 0.36 + 0.08 * late + 0.1 * knots + (0.2 if end else 0)
    return col, rough, -0.006 * late - 0.01 * knots  # cm


def main():
    nb = np.load(os.path.join(WORK, "normal.npy")) * 2 - 1
    ao = np.clip(np.load(os.path.join(WORK, "ao.npy"))[..., 0], 0, 1)
    bad = nb[..., 2] < 0.3
    nb[bad] = (0, 0, 1)
    k = np.asarray(Image.fromarray((bad * 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(2)), np.float32)[..., None] / 255
    nb = nb * (1 - k) + np.array((0, 0, 1), np.float32) * k
    col = np.zeros((T, T, 3), np.float32)
    col[:] = PINE * 0.8
    rough = np.full((T, T), 0.5, np.float32)
    sx, sy = np.zeros((T, T), np.float32), np.zeros((T, T), np.float32)
    aoe = np.full((T, T), 0.3, np.float32)

    def cloth(rect, colour, seed, gather=0.0, hem=0.0, wrinkle=1.0, pad=4):
        x0, y0, x1, y1 = rect
        w, h = x1 - x0, y1 - y0
        px_cm = w / (colour["cm"])
        c = colour["paint"](h, w, px_cm)
        hgt = cloth_height(h, w, px_cm, seed, gather) * wrinkle
        if hem:
            d = border_dist(h, w) / px_cm
            line = np.exp(-((d - hem) / 0.12) ** 2)
            hgt -= 0.05 * line
            c = c * (1 - 0.18 * line[..., None])
        wv = weave(h, w)
        c = c * (1 + 0.035 * wv[..., None]) * (1 + 0.05 * noise(h, w, 30 * px_cm, seed + 5))[..., None]
        gx, gy = slopes(hgt + 0.0015 * wv, px_cm)
        P = lambda a: np.pad(a, ((pad, pad), (pad, pad)) + ((0, 0),) * (a.ndim - 2), mode="edge")
        s = np.s_[y0 - pad:y1 + pad, x0 - pad:x1 + pad]
        col[s], sx[s], sy[s], rough[s], aoe[s] = P(c), P(gx), P(gy), 0.88, 0.45

    d = L.DUVET
    def striped(cm, axis):
        def paint(h, w, p):
            c = (np.arange(h)[:, None] if axis else np.arange(w)[None, :]) / p
            return np.broadcast_to(stripes(c + 9.0), (h, w, 3)).copy()
        return dict(cm=cm, paint=paint)

    plain = lambda cm, c: dict(cm=cm, paint=lambda h, w, p: np.broadcast_to(c, (h, w, 3)).copy())
    cloth(L.UV_DUVET, striped((d[1] - d[0]) * 100, 1), 1, hem=1.2)
    cloth(L.UV_DUVET_UNDER, plain((d[1] - d[0]) * 100, CREAM * 0.97), 2)
    pw = L.PILLOW[0] * 100
    cloth(L.UV_PILLOW[0], striped(pw, 0), 3, gather=0.3, hem=0.8)
    cloth(L.UV_PILLOW[2], striped(pw, 0), 4, gather=0.3)
    cloth(L.UV_PILLOW[1], dict(cm=pw, paint=lambda h, w, p: memphis(w, h, p)), 5, gather=0.3, hem=0.8)
    cloth(L.UV_PILLOW[3], dict(cm=pw, paint=lambda h, w, p: memphis(w, h, p)), 6, gather=0.3)
    m = L.UV_MATTRESS
    cloth(m, plain((m[2] - m[0]) / 1.5, SHEET), 7, wrinkle=0.5, pad=0)
    ms = np.s_[m[1]:m[3], m[0]:m[2]]
    aoe[ms], ao[ms] = 0.1, np.maximum(ao[ms], 0.5)

    for i, it in enumerate(json.load(open(os.path.join(WORK, "wood_rects.json")))):
        x0, y0, x1, y1 = it["rect"]
        pad = 3
        xa, ya, xb, yb = int(np.floor(x0)) - pad, int(np.floor(y0)) - pad, int(np.ceil(x1)) + pad, int(np.ceil(y1)) + pad
        c, r, hgt = wood(yb - ya, xb - xa, it["px"], 100 + i, it["end"])
        s = np.s_[ya:yb, xa:xb]
        col[s], rough[s], aoe[s] = c, r, 0.35
        sx[s], sy[s] = slopes(hgt, it["px"] / 100)

    n = np.stack([nb[..., 0] + sx, nb[..., 1] + sy, nb[..., 2]], -1)
    n /= np.linalg.norm(n, axis=-1, keepdims=True)
    C = np.clip(col, 0, 1) * (np.clip(ao, 0.12, 1) ** aoe)[..., None]
    orm = np.stack([ao, rough, np.zeros_like(ao)], -1)
    os.makedirs(os.path.join(HERE, "textures"), exist_ok=True)
    sv = lambda a, name: Image.fromarray((np.clip(a, 0, 1) * 255 + 0.5).astype(np.uint8)).save(os.path.join(HERE, "textures", name), optimize=True)
    sv(C, "bed_basecolor.png")
    sv(orm, "bed_orm.png")
    sv(n * 0.5 + 0.5, "bed_normal.png")


main()
