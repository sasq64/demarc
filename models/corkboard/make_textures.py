"""Paint the cork and the frame's wood: uv run --no-project --with pillow --with numpy --with scipy python -B make_textures.py"""

import os
import sys

import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter, map_coordinates
from scipy.spatial import cKDTree

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import layout as L

F, S = np.float32, L.SIZE
rng = np.random.default_rng(3)
srgb = lambda *c: np.array(c, F) / 255


def noise(shape, *sigma):
    a = gaussian_filter(rng.standard_normal(shape).astype(F), sigma, mode="wrap")
    return a / a.std()


def grains(h, w, mm):
    """Grains that are `mm` across: which one each texel is in, and how far from its edge, in mm."""
    step = mm * L.TEXELS
    n = int(h * w / step ** 2)
    points = rng.uniform((0, 0), (h, w), (n, 2))
    y, x = np.mgrid[0:h, 0:w].astype(F)
    bend = [noise((h, w), 3, 3) * 1.2 for _ in range(2)]
    near, which = cKDTree(points).query(np.stack([y + bend[0], x + bend[1]], -1).reshape(-1, 2), k=2, workers=-1)
    return which[:, 0].reshape(h, w), ((near[:, 1] - near[:, 0]) / L.TEXELS).reshape(h, w).astype(F)


def cork(h, w):
    which, edge = grains(h, w, 3.4)
    small, small_edge = grains(h, w, 1.5)
    tone = rng.standard_normal(which.max() + 1).astype(F)[which]
    fine = rng.standard_normal(small.max() + 1).astype(F)[small]
    light, tan, dark = srgb(240, 202, 146), srgb(220, 174, 116), srgb(124, 80, 46)
    t = np.clip(0.5 + 0.28 * tone + 0.16 * fine + 0.1 * noise((h, w), 60, 60), 0, 1)[..., None]
    col = tan * (1 - t) + light * t
    # A few grains are bark.
    bark = (rng.random(small.max() + 1) < 0.07)[small] | (rng.random(which.max() + 1) < 0.02)[which]
    bark = gaussian_filter(bark.astype(F), 0.8)
    col += (dark - col) * (0.75 * bark)[..., None]
    gap = np.clip(1 - edge / 0.35, 0, 1)
    col *= (1 - 0.3 * gap - 0.08 * np.clip(1 - small_edge / 0.3, 0, 1))[..., None]
    height = -0.25 * gap - 0.15 * bark + 0.05 * tone
    # The pinholes of what hung there.
    for y, x in rng.uniform((60, 60), (h - 60, w - 60), (70, 2)):
        ys, xs = np.ogrid[-4:5, -4:5]
        hole = np.exp(-((ys + y % 1) ** 2 + (xs + x % 1) ** 2) / 3)
        at = np.s_[int(y) - 4:int(y) + 5, int(x) - 4:int(x) + 5]
        col[at] *= 1 - 0.7 * hole[..., None]
        height[at] -= 0.4 * hole
    # What the frame keeps the light from.
    ys, xs = np.mgrid[0:h, 0:w]
    away = np.minimum(np.minimum(xs, w - 1 - xs), h - 1 - ys) / L.TEXELS
    shadow = np.maximum(0.45 * np.exp(-away / 4), 0.6 * np.exp(-((ys / L.TEXELS / 9) ** 2)))
    return col, height, np.full((h, w), 0.95, F), 1 - shadow


def wood(h, w):
    """Birch, its grain along x."""
    ys, xs = np.mgrid[0:h, 0:w].astype(F)
    bend = noise((h, w), 30, 260) * 7
    rings = map_coordinates(noise((h, 64), 2.2, 20), [ys + bend, xs * 0], order=1, mode="wrap")
    fibre = noise((h, w), 0.7, 45)
    col = srgb(232, 190, 128) * (1 + 0.06 * rings + 0.04 * fibre + 0.02 * noise((h, w), 40, 200))[..., None]
    fleck = np.clip(noise((h, w), 0.8, 9) - 2.6, 0, 1)
    col += (srgb(168, 120, 74) - col) * (0.6 * fleck)[..., None]
    return col, 0.02 * fibre + 0.02 * rings, 0.5 + 0.03 * fibre, np.ones((h, w), F)


def main():
    col = np.ones((S, S, 3), F) * srgb(200, 160, 110)
    height, rough, ao = np.zeros((S, S), F), np.full((S, S), 0.7, F), np.ones((S, S), F)

    def put(painted, x, y, wide, high):
        """With its edge drawn out into the gutter."""
        g = L.GUTTER // 2
        x0, y1 = round(x * L.TEXELS), S - round(y * L.TEXELS)
        y0 = y1 - high
        at = np.s_[y0 - g:y1 + g, x0 - g:x0 + wide + g]
        for whole, own in zip((col, height, rough, ao), painted):
            whole[at] = np.pad(own, ((g, g), (g, g)) + ((0, 0),) * (own.ndim - 2), "edge")

    wide, high = round(L.CORK_W * L.TEXELS), round(L.CORK_H * L.TEXELS)
    put(cork(high, wide), *L.CORK_AT, wide, high)
    wide, high = round(L.W * L.TEXELS), round(L.across()[-1] * L.TEXELS)
    # The room's light has no relief on it, so that is painted: the outer side, its edge, the front, the inner edge and side.
    for y, shades in zip(L.SIDES, ((0.3, 0.6, 0.85, 1.1, 0.9), (0.6, 0.8, 0.9, 0.9, 0.55), (0.9, 1.1, 1.0, 0.6, 0.3), (0.6, 0.8, 0.9, 0.9, 0.55))):
        painted = wood(high, wide)
        t = (high - 1 - np.arange(high)) / L.TEXELS
        side = np.clip(np.searchsorted(L.across(), t) - 1, 0, 4)
        painted[0][:] *= gaussian_filter(np.array(shades, F)[side], 1)[:, None, None]
        put(painted, L.EDGE, y, wide, high)

    gy, gx = np.gradient(height * L.TEXELS)
    nm = np.stack([-gx, gy, np.ones_like(gx)], -1)
    nm = nm / np.linalg.norm(nm, axis=-1, keepdims=True) * 0.5 + 0.5
    col *= (ao ** 0.4)[..., None]
    for a, name in ((col, "basecolor"), (nm, "normal"), (np.stack([ao, rough, np.zeros_like(ao)], -1), "orm")):
        Image.fromarray((np.clip(a, 0, 1) * 255 + 0.5).astype(np.uint8)).save(os.path.join(HERE, "textures", f"corkboard_{name}.png"))


main()
