"""Paint the window light's atlas from the triangles and occlusion build_windowlight.py dumped.
  uv run --no-project --with pillow --with numpy python -B make_textures.py <workdir>"""

import os
import sys

import numpy as np
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
WORK = sys.argv[1]
OUT = 256
SIZE = 2 * OUT
srgb = lambda *c: np.array(c, np.float32) / 255

# colour, roughness, how much occlusion darkens the colour
PAL = dict(orange=(srgb(232, 96, 28), .15, .35), opal=(srgb(236, 228, 208), .45, .5),
           white=(srgb(236, 234, 228), .4, .6), cord=(srgb(232, 228, 218), .4, .6))


def raster(uv):
    uv = uv.copy()
    uv[..., 1] = 1 - uv[..., 1]
    uv = uv * SIZE
    tid = np.full((SIZE, SIZE), -1, np.int32)
    best = np.full((SIZE, SIZE), -9., np.float32)
    P = 1.0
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
    return tid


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


def main():
    t = dict(np.load(os.path.join(WORK, "tris.npz")))
    tid = raster(t["uv"])
    mask = tid >= 0
    mats = [str(s) for s in t["mats"]]
    mat = t["mat"][tid[mask]]
    N = len(mat)
    col, rough, aoe = np.zeros((N, 3), np.float32), np.zeros(N, np.float32), np.zeros(N, np.float32)
    for n, (c, r, a) in PAL.items():
        k = mat == mats.index(n)
        col[k], rough[k], aoe[k] = c, r, a

    def full(v):
        a = np.zeros((SIZE, SIZE) + v.shape[1:], np.float32)
        a[mask] = v
        return dilate(a, mask, SIZE)  # to the edges, so far mips keep the colours

    ao = np.clip(np.load(os.path.join(WORK, "ao.npy"))[::-1], 0, 1)
    ao2 = np.asarray(Image.fromarray(ao).resize((SIZE, SIZE), Image.BILINEAR))
    ao2 = np.where(dilate(mask.astype(np.float32), mask, 6) > 0, ao2, 1)
    C = half(full(col) * (ao2 ** full(aoe))[..., None])
    orm = np.stack([ao, half(full(rough)), np.zeros((OUT, OUT), np.float32)], -1)
    nm = np.zeros((OUT, OUT, 3), np.float32) + (.5, .5, 1)
    out = os.path.join(HERE, "textures")
    sv = lambda a, n: Image.fromarray((np.clip(a, 0, 1) * 255 + .5).astype(np.uint8)).save(os.path.join(out, n), optimize=True)
    sv(C, "windowlight_basecolor.png")
    sv(orm, "windowlight_orm.png")
    sv(nm, "windowlight_normal.png")
    print("atlas fill %.0f%%" % (100 * mask.mean()))


main()
