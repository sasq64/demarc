"""Paint the shell's textures: tiling wallpaper and floor, and the paint atlas
with the occlusion build_shell.py baked.
  python3 shell_textures.py <workdir>"""

import os
import sys

import numpy as np
from PIL import Image, ImageFilter

import shell_layout as L

HERE = os.path.dirname(os.path.abspath(__file__))
WORK = sys.argv[1]
rng = np.random.default_rng(1984)
srgb = lambda *c: np.array(c, np.float32) / 255

WP_GROUND, WP_MOTIF, WP_RING, WP_DOT = srgb(224, 214, 192), srgb(160, 138, 108), srgb(186, 166, 132), srgb(198, 126, 52)
WP_GRID = 12  # motifs across one length
PINE_EARLY, PINE_LATE, PINE_KNOT, PINE_GAP = srgb(212, 172, 114), srgb(180, 130, 74), srgb(92, 56, 30), srgb(70, 46, 28)
PAINT, CEILING, PLASTIC = srgb(236, 233, 224), srgb(239, 237, 230), srgb(238, 236, 229)
STEEL, PAPER, OAK = srgb(184, 182, 174), srgb(238, 230, 208), srgb(176, 132, 82)
VENEER_EARLY, VENEER_LATE = srgb(204, 164, 108), srgb(170, 128, 78)
RUG = dict(b=srgb(52, 82, 132), l=srgb(112, 146, 184), w=srgb(220, 214, 198), d=srgb(58, 62, 74), g=srgb(150, 152, 156), r=srgb(150, 60, 48))
RUG_BANDS = "bbbbbbwwddwwllllllwwwbbbbggbbbbwwwlllldwdllllwwwrwwwbbbbbbbbddwwddbbbbbbbbwwwrwww"


def fnoise(h, w, lo, hi, ax=1.0, ay=1.0):
    """Tileable noise between lo and hi cycles per tile; ax, ay stretch it."""
    f = np.fft.fft2(rng.standard_normal((h, w)))
    fy, fx = np.fft.fftfreq(h)[:, None] * h * ay, np.fft.fftfreq(w)[None, :] * w * ax
    r = np.hypot(fx, fy)
    n = np.real(np.fft.ifft2(f * ((r >= lo) & (r <= hi))))
    return (n / (n.std() + 1e-9)).astype(np.float32)


def step(e0, e1, x):
    t = np.clip((x - e0) / (e1 - e0), 0, 1)
    return t * t * (3 - 2 * t)


def mix(a, b, t):
    return a + (b - a) * t[..., None]


def normal_map(hgt, wrap):
    if wrap:
        dx = (np.roll(hgt, -1, 1) - np.roll(hgt, 1, 1)) / 2
        dy = (np.roll(hgt, -1, 0) - np.roll(hgt, 1, 0)) / 2
    else:
        dy, dx = np.gradient(hgt)
    n = np.dstack([-dx, dy, np.ones_like(hgt)])
    return n / np.linalg.norm(n, axis=2, keepdims=True) * 0.5 + 0.5


def save(name, a):
    a = (np.clip(a, 0, 1) * 255 + 0.5).astype(np.uint8)
    Image.fromarray(a).save(os.path.join(HERE, "textures", name), optimize=True)


# ---------------------------------------------------------------- wallpaper

def wallpaper():
    n = 1024
    v, u = np.mgrid[0:n, 0:n].astype(np.float32) / n
    gu, gv = u * WP_GRID, v * WP_GRID
    iu, iv = np.round(gu), np.round(gv)
    du, dv = gu - iu, gv - iv
    even = ((iu + iv) % 2) == 0
    px = WP_GRID / n
    dia = np.abs(du) + np.abs(dv)
    solid = 1 - step(0.115 - px, 0.115 + px, dia)
    ring = step(0.20 - px, 0.20 + px, dia) * (1 - step(0.235 - px, 0.235 + px, dia))
    dot = 1 - step(0.045 - px, 0.045 + px, np.hypot(du, dv))
    ink = 0.85 + 0.1 * fnoise(n, n, 40, 200)
    col = np.broadcast_to(WP_GROUND, (n, n, 3)).copy()
    col *= (1 + 0.005 * fnoise(n, n, 2, 12) + 0.014 * fnoise(n, n, 100, 400))[..., None]
    col = mix(col, WP_MOTIF, np.where(even, solid, 0) * ink)
    col = mix(col, WP_RING, np.where(even, ring, 0) * ink)
    col = mix(col, WP_DOT, np.where(even, 0, dot) * ink)
    x = np.minimum(u, 1 - u) * n
    col *= (1 - 0.035 * np.exp(-(x / 1.5) ** 2))[..., None]
    weave = 0.30 * (np.abs(np.sin(np.pi * u * n / 4)) + np.abs(np.sin(np.pi * v * n / 4)))
    hgt = weave + 0.25 * fnoise(n, n, 60, 300) - 0.5 * np.exp(-(x / 1.5) ** 2)
    save("shell_wallpaper_basecolor.png", col)
    save("shell_wallpaper_normal.png", normal_map(hgt.astype(np.float32), True))


# ---------------------------------------------------------------- floor

def floor():
    n = 1024
    nb = round(L.FLOOR_TILE[0] / L.BOARD)
    bw = n // nb
    yy, xx = np.mgrid[0:n, 0:n].astype(np.float32)
    mmx, mmy = L.FLOOR_TILE[0] * 1000 / n, L.FLOOR_TILE[1] * 1000 / n
    warp = fnoise(n, n, 1, 5, ax=0.35)
    fibre = fnoise(n, n, 60, 400, ay=12.0)
    col = np.zeros((n, n, 3), np.float32)
    hgt = np.zeros((n, n), np.float32)
    for b in range(nb):
        sl = slice(b * bw, (b + 1) * bw)
        x, y = xx[:, sl] - b * bw, yy[:, sl]
        xl = x / bw
        tone, hue = 1 + rng.normal(0, 0.04), rng.normal(0, 0.015)
        q = rng.uniform(10, 20) * (xl + rng.uniform(0, 1)) + 3.0 * np.roll(warp[:, sl], rng.integers(n), 0)
        knot = np.zeros_like(x)
        for _ in range(rng.choice([0, 0, 1, 1])):
            kx, ky, kr = rng.uniform(0.2, 0.8) * bw, rng.uniform(0, n), rng.uniform(5, 11)
            dy = (y - ky + n / 2) % n - n / 2
            r = np.hypot((x - kx) * mmx, dy * mmy * 0.7)
            q += 2.5 * np.exp(-(r / (kr * 2.2)) ** 2)
            knot = np.maximum(knot, 1 - step(kr * 0.6, kr * 1.1, r))
        late = (0.5 + 0.5 * np.cos(2 * np.pi * q)) ** 3
        c = mix(np.broadcast_to(PINE_EARLY, x.shape + (3,)), PINE_LATE, late * 0.6)
        c = c * (tone * (1 + 0.035 * fibre[:, sl]))[..., None]
        c[..., 0] *= 1 + hue
        c = mix(c, PINE_KNOT, knot * 0.7)
        edge = np.minimum(x, bw - 1 - x)
        gap = 1 - step(0.3, 1.6, edge)
        col[:, sl] = mix(c, PINE_GAP, gap * 0.8)
        hgt[:, sl] = -1.6 * gap + 0.12 * late - 0.5 * (1 - step(0, 5, edge)) - 0.4 * knot
    save("shell_floor_basecolor.png", col)
    save("shell_floor_normal.png", normal_map(hgt, True))


# ---------------------------------------------------------------- paint atlas

A = L.ATLAS
base = np.broadcast_to(PAINT, (A, A, 3)).copy()
norm = np.broadcast_to(np.array([0.5, 0.5, 1], np.float32), (A, A, 3)).copy()
orm = np.broadcast_to(np.array([1, 0.5, 0], np.float32), (A, A, 3)).copy()


def grid(name):
    _, _, w, h = L.REGIONS[name]
    sy, sx = np.mgrid[0:h, 0:w].astype(np.float32)
    return (sx + 0.5) / w, (sy + 0.5) / h


def put(name, col, hgt=None, rough=0.5, metal=0.0, ao=None, wrap=False):
    x, y, w, h = L.REGIONS[name]
    g = L.PAD if wrap else L.PAD // 2
    full = lambda v: np.broadcast_to(np.asarray(v, np.float32), (h, w)).copy()
    col = np.broadcast_to(col, (h, w, 3)).astype(np.float32)
    layers = [col, normal_map(full(0.0) if hgt is None else hgt.astype(np.float32), wrap),
              np.dstack([full(1.0) if ao is None else ao, full(rough), full(metal)])]
    for dst, src in zip((base, norm, orm), layers):
        dst[y - g:y + h + g, x - g:x + w + g] = np.pad(src, ((g, g), (g, g), (0, 0)), mode="wrap" if wrap else "edge")


def rounded(X, Y, half, r):
    """Distance outside a rounded square, in the units of X and Y."""
    qx, qy = np.abs(X) - (half - r), np.abs(Y) - (half - r)
    return np.hypot(np.maximum(qx, 0), np.maximum(qy, 0)) + np.minimum(np.maximum(qx, qy), 0) - r


def paint_rug():
    _, _, w, h = L.REGIONS["rug"]
    sx, sy = grid("rug")
    ln = L.RUG[2] + 0.012
    row = (np.arange(h) // 3)
    nrow = row[-1] + 1
    seq = "".join(c * 3 for c in RUG_BANDS)[:nrow // 2 + 1]
    seq = seq + seq[::-1]
    rowcol = np.array([RUG[c] for c in seq[:nrow]]) * (1 + rng.normal(0, 0.07, (nrow, 1)))

    def walks(width):
        a = np.cumsum(rng.normal(0, 1, (nrow, w)), axis=1)
        a -= np.linspace(0, 1, w)[None, :] * a[:, -1:]
        k = np.exp(-np.linspace(-3, 3, width) ** 2)
        a = np.array([np.convolve(r, k / k.sum(), mode="same") for r in a])
        a -= a.mean(axis=1, keepdims=True)
        return a / a.std()

    walk = walks(41)
    col = rowcol[row][:, None, :] * (1 + 0.10 * walk[row] + 0.04 * rng.normal(0, 1, (h, w)))[..., None]
    other = np.array([RUG[c] for c in rng.choice(list("wwlgbd"), nrow)])
    rag = step(0.5, 0.8, walks(25)) * rng.uniform(0.3, 0.9, (nrow, 1))
    col = mix(col, np.broadcast_to(other[row][:, None, :], col.shape), rag[row])
    warp = np.cos(2 * np.pi * np.arange(w) / 5.8)[None, :]
    col *= (1 + 0.05 * warp)[..., None]
    y = np.arange(h)[:, None].astype(np.float32)
    hgt = 0.9 * np.abs(np.sin(np.pi * y / 3)) + 0.3 * warp + 0.3 * walk[row]
    end = np.minimum(sy, 1 - sy) * ln
    fringe = 1 - step(0.014, 0.016, end)
    thread = 0.80 + 0.2 * np.abs(np.cos(np.pi * np.arange(w) / 2.6))[None, :] + 0.05 * rng.normal(0, 1, (h, w))
    col = mix(col, srgb(224, 216, 194) * thread[..., None], fringe)
    hgt = np.where(fringe > 0.5, 0.8 * thread, hgt)
    put("rug", col, hgt, rough=1.0)
    _, _, w, h = L.REGIONS["fringe"]
    sx, sy = grid("fringe")
    thread = 0.78 + 0.22 * np.abs(np.cos(np.pi * sx * 9)) - 0.10 * sy
    put("fringe", srgb(226, 218, 196) * thread[..., None], 1.5 * thread, rough=1.0)


def paint_door():
    _, _, w, h = L.REGIONS["door"]
    sx, sy = grid("door")
    lw = L.DOOR_X1 - L.DOOR_X0 - 2 * L.FRAME
    lh = L.DOOR_H - L.FRAME - L.LEAF_Z0
    hx, hy = 1 - L.BACKSET / lw, 1 - (L.HANDLE_Z - L.LEAF_Z0) / lh
    # three leaves of oak veneer, grain upright
    warp = fnoise(h, w, 1, 4, ax=0.4)
    leaf = np.minimum(np.floor(sx * 3), 2)
    xl = sx * 3 - leaf
    xl = np.where(leaf % 2 == 1, 1 - xl, xl)
    late = (0.5 + 0.5 * np.cos(2 * np.pi * (13 * xl + 1.0 * warp + 5 * (xl - 0.5) ** 2 * np.cos(sy * 4)))) ** 2
    pores = fnoise(h, w, 80, 400, ay=20.0)
    smudge = np.exp(-(((sx - hx + 0.05) * lw / 0.09) ** 2 + ((sy - hy) * lh / 0.13) ** 2))
    scuff = (1 - step(0.0, 0.10, 1 - sy)) * (0.5 + 0.5 * fnoise(h, w, 3, 20))
    shade = 1 + 0.05 * pores - 0.06 * smudge * (0.7 + 0.3 * fnoise(h, w, 4, 30)) - 0.06 * np.clip(scuff, 0, 1)
    shade *= 1 + 0.025 * (leaf - 1)
    col = mix(np.broadcast_to(VENEER_EARLY, (h, w, 3)), VENEER_LATE, late * 0.45) * shade[..., None]
    put("door", col, 0.10 * pores, rough=0.42)
    put("leafedge", VENEER_LATE * 1.05, rough=0.5)
    put("white", PAINT, rough=0.45)
    put("dark", srgb(14, 13, 12), rough=0.9)


def paint_trim():
    for name, top, bottom in (("casing", 0.16, 0.85), ("skirting", 0.2, 1.0), ("moulding", 0.0, 1.0)):
        _, _, w, h = L.REGIONS[name]
        sx, sy = grid(name)
        streak = fnoise(h, w, 4, 60, ax=8.0)
        col = PAINT * (1 + 0.004 * streak)[..., None]
        ao = np.ones((h, w), np.float32)
        hgt = np.zeros((h, w), np.float32)
        if name == "casing":
            ao = 1 - 0.12 * (1 - step(top - 0.02, top + 0.02, sy)) - 0.22 * step(bottom - 0.02, bottom + 0.02, sy)
        elif name == "skirting":
            dust = 1 - step(0.06, 0.12, sy)
            col = mix(col, col * srgb(226, 222, 212), dust)
            scuff = np.clip(fnoise(h, w, 2, 30, ax=3.0) - 1.2, 0, 1) * step(0.35, 0.6, sy)
            col *= (1 - 0.12 * scuff)[..., None]
            ao = 1 - 0.30 * step(0.72, 1.0, sy) ** 2
            hgt = -0.8 * np.exp(-((sy - top) * h / 1.5) ** 2)
        else:
            ao = 1 - 0.22 * (1 - step(0.0, 0.35, sy)) - 0.22 * step(0.65, 1.0, sy)
        put(name, col, hgt, rough=0.38, ao=ao)
    _, _, w, h = L.REGIONS["sill"]
    grain = fnoise(h, w, 6, 120, ax=10.0)
    col = OAK * (1 + 0.07 * grain + 0.03 * fnoise(h, w, 1, 6))[..., None]
    put("sill", col, 0.2 * grain, rough=0.4)


def paint_units():
    for name in ("switch", "socket"):
        _, _, w, h = L.REGIONS[name]
        sx, sy = grid(name)
        ext = (L.UNIT + 0.016) * 1000
        X, Y = (sx - 0.5) * ext, (0.5 - sy) * ext
        half = L.UNIT * 500 - 1.5
        out = rounded(X, Y, half, 5.0)
        col = PLASTIC * (1 - 0.10 * step(-0.6, 0.6, out))[..., None]
        hgt = -1.5 * step(-1.5, 1.0, out)
        rough = np.full((h, w), 0.4, np.float32)
        metal = np.zeros((h, w), np.float32)
        if name == "switch":
            rk = rounded(X, Y, 26.0, 2.0)
            gapl = step(-0.2, 0.3, rk) * (1 - step(1.2, 1.7, rk))
            col = mix(col, srgb(96, 94, 90), gapl * 0.9)
            col *= (1 + 0.025 * np.clip(Y / 26, -1, 1) * (rk < 0))[..., None]
            hgt -= 1.2 * gapl
        else:
            R_ = L.WELL_R * 1000
            r = np.hypot(X, Y)
            wall = step(R_ * 0.72 - 0.3, R_ * 0.72 + 0.3, r) * (1 - step(R_ - 0.3, R_ + 0.3, r))
            bottom = 1 - step(R_ * 0.72 - 0.3, R_ * 0.72 + 0.3, r)
            col = mix(col, PLASTIC * (0.80 + 0.12 * (r - R_ * 0.72) / (R_ * 0.28))[..., None], wall)
            col = mix(col, PLASTIC * 0.90, bottom)
            lip = np.exp(-((r - R_ - 0.6) / 0.5) ** 2)
            col *= (1 - 0.10 * lip)[..., None]
            notch = (np.abs(Y) < 2.6) & (r > R_ * 0.72) & (r < R_ + 0.4)
            col = mix(col, PLASTIC * 0.62, notch.astype(np.float32))
            clip = ((np.abs(X) < 2.8) & (r > R_ * 0.60) & (r < R_ + 0.2)).astype(np.float32)
            col = mix(col, srgb(170, 168, 160), clip)
            metal += 0.6 * clip
            rough -= 0.1 * clip
            for hx in (-7.1, 7.1):
                hole = 1 - step(1.6, 2.1, np.hypot(X - hx, Y))
                col = mix(col, srgb(22, 20, 18), hole)
                hgt -= 3 * hole
            screw = 1 - step(1.5, 1.9, r)
            col = mix(col, srgb(150, 149, 143), screw)
            col = mix(col, srgb(70, 68, 64), screw * (np.abs(Y - X * 0.4) < 0.35))
            metal += 0.6 * screw
        put(name, col, hgt, rough=rough, metal=metal)


def paint_metal():
    _, _, w, h = L.REGIONS["plate"]
    sx, sy = grid("plate")
    X, Y = (sx - 0.5) * (L.PLATE[0] + 0.008) * 1000, (0.5 - sy) * (L.PLATE[1] + 0.008) * 1000
    zc = L.HANDLE_Z + 0.035 - L.PLATE[1] / 2
    brush = fnoise(h, w, 10, 120, ay=10.0)
    col = np.broadcast_to(STEEL, (h, w, 3)) * (1 + 0.015 * brush)[..., None]
    hgt = np.zeros((h, w), np.float32)
    yk = (L.KEY_Z - zc) * 1000
    key = np.maximum(1 - step(2.6, 3.2, np.hypot(X, Y - yk - 2)),
                     ((Y < yk + 2) & (Y > yk - 7) & (np.abs(X) < 1.3 + (yk + 2 - Y) * 0.12)).astype(np.float32))
    col = mix(col, srgb(18, 17, 16), key)
    hgt -= 3 * key
    yh = (L.HANDLE_Z - zc) * 1000
    collar = np.exp(-((np.hypot(X, Y - yh) - 12.5) / 0.8) ** 2)
    col *= (1 - 0.35 * collar)[..., None]
    for ys in (yh + 22, yk - 22):
        s = 1 - step(1.9, 2.5, np.hypot(X, Y - ys))
        col *= (1 - 0.25 * s * (0.6 + 0.4 * (np.abs(X - (Y - ys) * 0.5) < 0.5)))[..., None]
    put("plate", col, hgt, rough=0.34, metal=0.7)
    for name, ax, ay in (("lever", 10.0, 1.0), ("hinge", 1.0, 10.0)):
        _, _, w, h = L.REGIONS[name]
        col = np.broadcast_to(STEEL, (h, w, 3)) * (1 + 0.04 * fnoise(h, w, 4, 60, ax=ax, ay=ay))[..., None]
        put(name, col, rough=0.32, metal=0.7)


def paint_lamp():
    _, _, w, h = L.REGIONS["globe"]
    sx, sy = grid("globe")
    col = PAPER * (1 + 0.03 * fnoise(h, w, 6, 60) + 0.015 * fnoise(h, w, 60, 250))[..., None]
    ribs = 20
    d = (sy * ribs - 0.5) - np.round(sy * ribs - 0.5)
    rib = np.exp(-(d * h / ribs / 1.2) ** 2)
    gd = (sx * 8) - np.round(sx * 8)
    gore = np.exp(-(gd * w / 8 / 0.8) ** 2)
    col *= (1 - 0.08 * rib - 0.04 * gore - 0.05 * np.abs(sy - 0.5) * 2)[..., None]
    put("globe", col, 0.7 * rib + 0.05 * fnoise(h, w, 30, 200), rough=0.95)
    _, _, w, h = L.REGIONS["bulb"]
    sx, sy = grid("bulb")
    r = np.hypot(sx - 0.5, sy - 0.5) * 2
    col = mix(np.broadcast_to(srgb(96, 88, 72), (h, w, 3)), srgb(54, 48, 40), step(0.2, 0.9, r))
    col = mix(col, srgb(150, 146, 136), ((np.abs(sx - 0.5) < 0.012) | (np.abs(sy - 0.5) < 0.012)).astype(np.float32) * 0.8)
    col = mix(col, srgb(224, 220, 206), 1 - step(0.26, 0.32, r))
    col = mix(col, PAPER * 0.8, step(0.9, 0.96, r))
    put("bulb", col, rough=0.6)
    put("cup", PLASTIC, rough=0.4)
    put("cord", srgb(226, 224, 216), rough=0.5)


def paint_ceiling():
    _, _, w, h = L.REGIONS["ceiling"]
    stipple = fnoise(h, w, 50, 170)
    col = CEILING * (1 + 0.012 * stipple + 0.006 * fnoise(h, w, 2, 8))[..., None]
    put("ceiling", col, 0.55 * stipple, rough=0.92, wrap=True)


def atlas():
    paint_rug()
    paint_door()
    paint_trim()
    paint_units()
    paint_metal()
    paint_lamp()
    paint_ceiling()
    ao = np.load(os.path.join(WORK, "ao.npy"))
    ao = Image.fromarray((np.clip(ao, 0, 1) * 255 + 0.5).astype(np.uint8)).filter(ImageFilter.GaussianBlur(1.2))
    ao = np.asarray(ao, np.float32) / 255
    orm[..., 0] *= ao
    save("shell_paint_basecolor.png", base)
    save("shell_paint_normal.png", norm)
    save("shell_paint_orm.png", orm)


os.makedirs(os.path.join(HERE, "textures"), exist_ok=True)
wallpaper()
floor()
atlas()
