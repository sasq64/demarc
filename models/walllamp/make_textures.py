"""Paint the wall lamp's atlas from the triangles and occlusion build_walllamp.py dumped.
  python make_textures.py <workdir>   (needs numpy and pillow)"""

import math
import os
import sys

import numpy as np
from PIL import Image

import layout as L

HERE = os.path.dirname(os.path.abspath(__file__))
WORK = sys.argv[1]
OUT = 512
SIZE = 2 * OUT
srgb = lambda *c: np.array(c, np.float32) / 255

# colour, roughness, metallic, how much occlusion darkens the colour
PAL = dict(
    enamel=(srgb(214, 92, 22), .26, 0, .45), white=(srgb(238, 234, 224), .34, 0, .25),
    zinc=(srgb(186, 186, 184), .3, 1, .5), black=(srgb(26, 25, 24), .5, 0, .3),
    cord=(srgb(226, 222, 208), .5, 0, .4), bulb=(srgb(250, 247, 238), .55, 0, 0))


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

    def h(a, b, c):
        return tab[((a * 73856093) ^ (b * 19349663) ^ (c * 83492791)) & 65535]

    r = 0
    for dx in (0, 1):
        for dy in (0, 1):
            for dz in (0, 1):
                r = r + h(i[:, 0] + dx, i[:, 1] + dy, i[:, 2] + dz) * np.abs(1 - dx - f[:, 0]) * np.abs(1 - dy - f[:, 1]) * np.abs(1 - dz - f[:, 2])
    return r


def step(e0, e1, x):
    t = np.clip((x - e0) / (e1 - e0), 0, 1)
    return t * t * (3 - 2 * t)


def paint(t, tid, bar):
    N = len(tid)
    w = np.stack([bar[:, 0], bar[:, 1], 1 - bar.sum(1)], 1)
    pos = (t["pos"][tid] * w[..., None]).sum(1).astype(np.float32)
    mat = t["mat"][tid]
    mats = [str(s) for s in t["mats"]]
    col = np.zeros((N, 3), np.float32)
    rough, metal, aoe = np.zeros(N, np.float32), np.zeros(N, np.float32), np.zeros(N, np.float32)
    h = np.zeros(N, np.float32)  # height, mm
    for n, (c, r, m, a) in PAL.items():
        k = mat == mats.index(n)
        col[k], rough[k], metal[k], aoe[k] = c, r, m, a
    big, fine = noise(pos, 22, 1), noise(pos, 1.3, 2)

    k = mat == mats.index("enamel")
    col[k] *= (1 + .05 * big[k])[:, None]
    rough[k] += .05 * noise(pos[k], 9, 3) + .03 * fine[k]
    h[k] = .006 * fine[k]  # orange peel
    chip = step(.84, .9, noise(pos, 2.6, 4) * .55 + noise(pos, 11, 5) * .45) * k
    col += chip[:, None] * (srgb(58, 50, 46) - col)
    rough += chip * .3
    h -= chip * .05

    # vent holes around the top of the shade, on both sides of the sheet
    ax, top = np.array(L.axis(), np.float32), np.array(L.on_axis(0), np.float32)
    d = pos - top
    tt = d @ ax
    rad = d - tt[:, None] * ax
    ang = np.arctan2(rad[:, 0], rad @ np.array([0, ax[2], -ax[1]], np.float32))
    rr = np.linalg.norm(rad, axis=1)
    per = 2 * math.pi / L.VENTS
    da = (ang + per / 2) % per - per / 2
    shade = (k | (mat == mats.index("white"))) & (tt > L.SH_CAP[2] + 2.5) & (tt < 40) & (rr > 20)
    hole = (1 - step(L.VENT_R - .5, L.VENT_R + .5, np.hypot(da * rr, (tt - L.VENT_T) * 1.08))) * shade
    col += hole[:, None] * (srgb(14, 13, 12) - col)
    rough += hole * .5
    h -= hole * .25

    k = mat == mats.index("white")
    col[k] *= (1 - .03 + .03 * big[k])[:, None]
    rough[k] += .04 * fine[k]

    k = mat == mats.index("zinc")
    col[k] *= (1 + .07 * noise(pos[k], 4, 6))[:, None]
    rough[k] += .1 * noise(pos[k], 2.5, 7)

    k = (mat == mats.index("black")) | (mat == mats.index("cord")) | (mat == mats.index("bulb"))
    rough[k] += .05 * fine[k]
    return col, np.clip(rough, .05, 1), metal, h, aoe, mat == mats.index("bulb")


def dilate(img, mask, n):
    img, mask = img.copy(), mask.copy()
    for _ in range(n):
        for ax, s in ((0, 1), (0, -1), (1, 1), (1, -1)):
            m = np.roll(mask, s, ax) & ~mask
            img[m] = np.roll(img, s, ax)[m]
            mask |= m
    return img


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


def half(a):
    return (a[::2, ::2] + a[1::2, ::2] + a[::2, 1::2] + a[1::2, 1::2]) / 4


def main():
    t = dict(np.load(os.path.join(WORK, "tris.npz")))
    tid, bar = raster(t)
    mask = tid >= 0
    col, rough, metal, h, aoe, glow = paint(t, tid[mask], bar[mask])

    def full(v, n=10):
        a = np.zeros((SIZE, SIZE) + v.shape[1:], np.float32)
        a[mask] = v
        return dilate(a, mask, n)

    # mm per texel, for slopes
    e1, e2 = t["pos"][:, 1] - t["pos"][:, 0], t["pos"][:, 2] - t["pos"][:, 0]
    u1, u2 = t["uv"][:, 1] - t["uv"][:, 0], t["uv"][:, 2] - t["uv"][:, 0]
    a3 = np.linalg.norm(np.cross(e1, e2), axis=1)
    a2 = np.abs(u1[:, 0] * u2[:, 1] - u1[:, 1] * u2[:, 0]) * SIZE ** 2
    mpt = np.sqrt(a3 / np.maximum(a2, 1e-9))
    print("atlas fill %.0f%%, median %.2f mm per texel" % (100 * mask.mean(), 2 * np.median(mpt[tid[mask]])))
    H, S = full(h), full(np.clip(mpt[tid[mask]], .02, 2).astype(np.float32))
    S[S == 0] = 1
    gx = (np.roll(H, -1, 1) - np.roll(H, 1, 1)) / (2 * S)
    gy = (np.roll(H, -1, 0) - np.roll(H, 1, 0)) / (2 * S)
    nm = np.stack([-gx, gy, np.ones_like(H)], -1)
    nm = half(nm / np.linalg.norm(nm, axis=-1, keepdims=True))
    nm /= np.linalg.norm(nm, axis=-1, keepdims=True)

    ao = np.clip(np.load(os.path.join(WORK, "ao.npy"))[::-1], 0, 1)
    ao2 = np.asarray(Image.fromarray(ao).resize((SIZE, SIZE), Image.BILINEAR))
    ao2 = np.where(full(glow.astype(np.float32)) > .5, 1, ao2)
    C = full(col) * (ao2 ** full(aoe))[..., None]
    grown = dilate(mask.astype(np.float32), mask, 10) > 0
    C = half(fill(C, grown))
    orm = np.stack([half(ao2), half(full(rough)), half(full(metal))], -1)
    out = os.path.join(HERE, "textures")
    sv = lambda a, n: Image.fromarray((np.clip(a, 0, 1) * 255 + .5).astype(np.uint8)).save(os.path.join(out, n), optimize=True)
    sv(C, "walllamp_basecolor.png")
    sv(orm, "walllamp_orm.png")
    sv(nm * .5 + .5, "walllamp_normal.png")


main()
