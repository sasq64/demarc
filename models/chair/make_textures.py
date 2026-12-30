"""Paint the chair's atlas around the occlusion build_chair.py baked.
  uv run --no-project --with pillow --with numpy python make_textures.py <workdir>"""

import os
import sys

import numpy as np
from PIL import Image

sys.dont_write_bytecode = True
import layout as L

HERE = os.path.dirname(os.path.abspath(__file__))
WORK = sys.argv[1]
T = L.TEX
rng = np.random.default_rng(1969)
srgb = lambda *c: np.array(c, np.float32) / 255

LEATHER, LEATHER_WORN, LEATHER_DARK = srgb(120, 60, 32), srgb(162, 98, 58), srgb(62, 28, 14)
CANVAS = srgb(104, 86, 70)
CHROME, ALU, SNAP = srgb(236, 236, 240), srgb(196, 197, 200), srgb(170, 168, 160)


def noise(h, w, cell):
    cy, cx = (cell, cell) if np.isscalar(cell) else cell
    g = rng.uniform(-1, 1, (max(2, int(h / cy) + 2), max(2, int(w / cx) + 2))).astype(np.float32)
    im = Image.fromarray(g).resize((int(g.shape[1] * cx), int(g.shape[0] * cy)), Image.BICUBIC)
    return np.asarray(im)[:h, :w]


def fbm(h, w, cell, octaves=4):
    cy, cx = (cell, cell) if np.isscalar(cell) else cell
    return sum(noise(h, w, (max(1.5, cy / 2 ** o), max(1.5, cx / 2 ** o))) / 2 ** o for o in range(octaves))


def smooth(x, a, b):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


base = np.empty((T, T, 3), np.float32)
base[:] = LEATHER
height = np.zeros((T, T), np.float32)  # in pixels of relief, roughly
rough = np.full((T, T), 0.5, np.float32)
metal = np.zeros((T, T), np.float32)
paint_ao = np.ones((T, T), np.float32)
baked = np.zeros((T, T), bool)


def leather(r, worn=0.0, pad=3):
    """Fill a rectangle with leather; returns its slices and size."""
    x0, y0, x1, y1 = r[0] - pad, r[1] - pad, r[2] + pad, r[3] + pad
    h, w = y1 - y0, x1 - x0
    s = (slice(y0, y1), slice(x0, x1))
    patina = fbm(h, w, 90, 3)
    k = np.clip(0.5 + 0.5 * patina + worn, 0, 1)[..., None]
    base[s] = LEATHER * (1 - 0.35 * k) + LEATHER_WORN * 0.35 * k + LEATHER * 0.06 * noise(h, w, 2)[..., None]
    height[s] = 0.1 * fbm(h, w, 5, 2) + 0.12 * fbm(h, w, (14, 40), 2)
    rough[s] = 0.5 - 0.08 * k[..., 0] + 0.04 * noise(h, w, 3)
    return s, h, w, pad


def front():
    r = L.UV_FRONT
    s, h, w, pad = leather(r)
    y, x = np.mgrid[0:h, 0:w].astype(np.float32)
    i = (x - pad) / (r[2] - r[0]) * L.NT
    j = (r[3] - r[1] - (y - pad)) / (r[3] - r[1]) * L.NS
    a, b = i / 2, j / 2
    p, q = (a + b) / 2, (a - b) / 2
    dp, dq = np.abs(p - np.round(p)), np.abs(q - np.round(q))
    m = smooth(j, L.TUFT_ROWS[0] - 1.6, L.TUFT_ROWS[0] - 0.2) * smooth(L.NS - j, 0.6, 2.0) * smooth(i, 0.7, 1.8) * smooth(L.NT - i, 0.7, 1.8)
    dome = (np.sin(np.pi * dp) * np.sin(np.pi * dq)) ** 0.55
    # folds run from button to button, a little crooked
    wob = 0.012 * noise(h, w, 18)
    fold = np.exp(-((np.minimum(dp, dq) + wob) / 0.045) ** 2) * (0.45 + 0.55 * np.exp(-(dp ** 2 + dq ** 2) / 0.3 ** 2))
    dimple = np.exp(-(dp ** 2 + dq ** 2) / 0.075 ** 2)
    rel = m * (dome - 0.45 * fold - 0.9 * dimple)
    height[s] += 5.0 * rel + 0.35 * fbm(h, w, (10, 26), 3) * (0.4 + m)
    # worn where one sits and leans: the seat's middle and the back's
    seat = np.exp(-((j - 12) / 5.0) ** 2 - ((i - L.NT / 2) / 4.0) ** 2) + 0.6 * np.exp(-((j - 26) / 7.0) ** 2 - ((i - L.NT / 2) / 3.5) ** 2)
    roll = smooth(L.TUFT_ROWS[0] - 1.5 - j, 0, 2.5)
    wear = np.clip(0.55 * seat * (0.4 + dome * m) + 0.5 * roll * (0.5 + 0.5 * fbm(h, w, 30, 3)), 0, 1)[..., None]
    c = base[s] * (1 - wear) + LEATHER_WORN * wear
    dark = np.clip(m * (0.3 * fold + 0.12 * (1 - dome)) + m * 0.8 * dimple, 0, 1)[..., None]
    c = c * (1 - dark) + LEATHER_DARK * dark
    button = (m > 0.5) & (dp ** 2 + dq ** 2 < 0.028 ** 2)
    c[button] = LEATHER * 0.8
    edge = np.minimum(np.minimum(i, L.NT - i) * (r[2] - r[0]) / L.NT, np.minimum(j, L.NS - j) * (r[3] - r[1]) / L.NS)
    piping = np.exp(-((edge - 7) / 1.6) ** 2)
    c *= (1 - 0.45 * piping)[..., None]
    height[s] -= 1.2 * piping
    base[s] = c
    rough[s] = np.clip(rough[s] - 0.12 * wear[..., 0] + 0.15 * dark[..., 0], 0.3, 0.8)
    paint_ao[s] = 1 - 0.4 * m * (0.6 * fold + 0.4 * (1 - dome)) - 0.3 * m * dimple


def canvas():
    r = L.UV_BACK
    pad = 3
    s = (slice(r[1] - pad, r[3] + pad), slice(r[0] - pad, r[2] + pad))
    h, w = r[3] - r[1] + 2 * pad, r[2] - r[0] + 2 * pad
    y, x = np.mgrid[0:h, 0:w].astype(np.float32)
    weave = np.sin(x * np.pi / 2) * np.sin(y * np.pi / 2 + (np.floor(x / 2) % 2) * np.pi)
    slub = noise(h, w, (2, 30)) * 0.5 + noise(h, w, (30, 2)) * 0.5
    base[s] = CANVAS * (1 + 0.10 * weave + 0.10 * slub + 0.06 * fbm(h, w, 80, 2))[..., None]
    height[s] = 0.35 * weave + 0.2 * slub
    rough[s] = 0.92


def head():
    s, h, w, pad = leather(L.UV_HEAD, worn=0.25)
    y, x = np.mgrid[0:h, 0:w].astype(np.float32)
    u = (x - pad) / (w - 2 * pad)
    height[s] += 0.8 * fbm(h, w, (30, 8), 3) * (0.3 + smooth(np.abs(u - 0.5), 0.2, 0.5))
    seam = np.exp(-((np.abs(u - 0.5) - 0.44) / 0.012) ** 2)
    height[s] -= 1.5 * seam
    base[s] *= (1 - 0.4 * seam)[..., None]


def flap(r):
    s, h, w, pad = leather(r, worn=0.1)
    y, x = np.mgrid[0:h, 0:w].astype(np.float32)
    e = np.minimum(np.minimum(x, w - 1 - x), np.minimum(y, h - 1 - y))
    stitch = np.exp(-((e - 10) / 1.3) ** 2)
    c = base[s] * (1 - 0.4 * stitch)[..., None]
    height[s] -= stitch
    for fx in (0.2, 0.8):
        d = np.hypot(x - fx * w, y - 0.52 * h)
        c[d < 5.5] = SNAP
        c[(d >= 5.5) & (d < 7)] *= 0.6
        rough[s][d < 5.5] = 0.3
        height[s] += 2.0 * (d < 5.5) - 1.0 * np.exp(-(d / 12.0) ** 2)
    base[s] = c


def tube():
    s, h, w, pad = leather(L.UV_TUBE, worn=0.15)
    y = np.mgrid[0:h, 0:w][0].astype(np.float32)
    seam = np.exp(-((y - h / 2) / 1.2) ** 2)
    base[s] *= (1 - 0.35 * seam)[..., None]
    height[s] -= seam


def metal_patch(r, colour, ro, brushed):
    pad = 8
    s = (slice(r[1] - pad, r[3] + pad), slice(r[0] - pad, r[2] + pad))
    h, w = r[3] - r[1] + 2 * pad, r[2] - r[0] + 2 * pad
    base[s] = colour * (1 + 0.03 * noise(h, w, (60, 2) if brushed else 40))[..., None]
    height[s] = 0.15 * noise(h, w, (40, 1.5)) if brushed else 0
    rough[s] = ro + (0.05 * noise(h, w, (50, 2)) if brushed else 0.03 * noise(h, w, 30))
    metal[s] = 1


front()
canvas()
head()
for r in L.UV_FLAP:
    flap(r)
tube()
metal_patch(L.UV_CHROME, CHROME, 0.12, False)
metal_patch(L.UV_ALU, ALU, 0.38, True)

ao = np.load(os.path.join(WORK, "ao.npy")).astype(np.float32)
occ = np.ones((T, T), np.float32)
for r in (L.UV_FRONT, L.UV_BACK, L.UV_HEAD, *L.UV_FLAP):
    s = (slice(r[1] - 3, r[3] + 3), slice(r[0] - 3, r[2] + 3))
    occ[s] = np.clip(ao[s] ** 0.8, 0.15, 1)
s = (slice(L.UV_TUBE[1], L.UV_TUBE[3]), slice(L.UV_TUBE[0], L.UV_TUBE[2]))
occ[s] = 0.85
occ *= paint_ao

gy, gx = np.gradient(height)
n = np.stack([-gx, gy, np.ones_like(gx)], -1)
n /= np.linalg.norm(n, axis=-1, keepdims=True)
os.makedirs(os.path.join(HERE, "textures"), exist_ok=True)
save = lambda a, name: Image.fromarray((np.clip(a, 0, 1) * 255 + 0.5).astype(np.uint8)).save(os.path.join(HERE, "textures", name))
save(base, "chair_basecolor.png")
save(n * 0.5 + 0.5, "chair_normal.png")
save(np.stack([occ, rough, metal], -1), "chair_orm.png")
