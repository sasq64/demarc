"""Paint the lamps' atlas from the triangles and occlusion build_reclamps.py dumped.
  python make_textures.py <workdir>   (needs numpy and pillow)"""

import math
import os
import sys

import numpy as np
from PIL import Image

import layout as L

HERE = os.path.dirname(os.path.abspath(__file__))
WORK = sys.argv[1]
OUT = 2048
SIZE = 2 * OUT
srgb = lambda *c: np.array(c, np.float32) / 255

# colour, roughness, metallic, how much occlusion darkens the colour
PAL = dict(
    brass=(srgb(190, 146, 70), .3, 1, .5), wood=(srgb(74, 44, 23), .45, 0, .4), ceramic=(srgb(176, 98, 36), .16, 0, .35),
    black=(srgb(30, 28, 26), .5, 0, .3), glass=(srgb(226, 150, 50), .2, 0, 0), fabric=(srgb(216, 197, 160), .9, 0, 0),
    lining=(srgb(236, 226, 200), .85, 0, 0), opal=(srgb(244, 218, 170), .28, 0, 0))
CAME = srgb(46, 40, 32)
TRIM = srgb(170, 142, 100)
GLASS = [srgb(*c) for c in ((228, 150, 48), (238, 182, 84), (196, 108, 36), (240, 212, 146), (214, 130, 40))]
RED, ORANGE = srgb(168, 36, 26), srgb(214, 92, 24)
GREENS = [srgb(64, 118, 50), srgb(42, 92, 48), srgb(92, 136, 56)]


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


def pick(ids, seed, cols):
    tab = np.random.default_rng(seed).integers(0, len(cols), 4096)
    return np.array(cols, np.float32)[tab[ids & 4095]]


def leaded(p, col, rough, h):
    """The pendant's shade: amber gores, a belt of red ovals in green, a skirt of small panes."""
    z, ang, r = p[:, 2], np.arctan2(p[:, 1], p[:, 0]), np.hypot(p[:, 0], p[:, 1])
    g = L.P_GORES
    zone = np.digitize(-z, [-v for v in L.P_RINGS])
    n = np.where(zone == 3, 2 * g, g)
    u = ang / (2 * math.pi) * n + np.where(zone == 1, .5, 0) + 64
    cell = np.floor(u).astype(np.int64)
    f = u - cell
    d = np.minimum(f, 1 - f) / n * 2 * math.pi * r
    for zr in L.P_RINGS:
        d = np.minimum(d, np.abs(z - zr) * 1.2)
    zb = (L.P_RINGS[1] + L.P_RINGS[2]) / 2
    e = np.hypot((f - .5) / n * 2 * math.pi * r / 27, (z - zb) / 21)
    belt = zone == 2
    d = np.where(belt, np.minimum(d, np.abs(e - 1) * 21), d)
    c = pick(cell + zone * 64, 11, GLASS)
    c = np.where((zone == 3)[:, None], np.where((cell % 2 == 0)[:, None], GLASS[2], GLASS[0]), c)
    c = np.where(belt[:, None], pick(cell, 12, GREENS), c)
    c = np.where((belt & (e < 1))[:, None], np.where((cell % 2 == 0)[:, None], RED, ORANGE), c)
    streak = .6 * noise(p * np.array([1, 1, .35], np.float32), 7, 13) + .4 * noise(p, 26, 14)
    c = c * (1 + .2 * streak)[:, None]
    c += (step(.25, .7, noise(p, 12, 15)) * .18)[:, None] * (srgb(246, 226, 170) - c)
    came = np.maximum(1 - step(1.5, 2.3, d), (zone == 4).astype(np.float32))
    col[:] = c + came[:, None] * (CAME - c)
    rough[:] = .2 + .4 * came + .04 * streak
    h[:] = .6 * came + .05 * streak


def paint(t, tid, bar):
    N = len(tid)
    w = np.stack([bar[:, 0], bar[:, 1], 1 - bar.sum(1)], 1)
    pos = (t["pos"][tid] * w[..., None]).sum(1).astype(np.float32)
    mat, lamp = t["mat"][tid], t["obj"][tid] // 2
    mats = [str(s) for s in t["mats"]]
    col = np.zeros((N, 3), np.float32)
    rough, metal, aoe = np.zeros(N, np.float32), np.zeros(N, np.float32), np.zeros(N, np.float32)
    h = np.zeros(N, np.float32)  # height, mm
    for n, (c, r, m, a) in PAL.items():
        k = mat == mats.index(n)
        col[k], rough[k], metal[k], aoe[k] = c, r, m, a
    # the stair light's axis is Y: turn it up, so that every lamp is painted about Z
    s = lamp == 3
    pos[s] = pos[s][:, [0, 2, 1]]
    ang = np.arctan2(pos[:, 1], pos[:, 0])
    big, fine = noise(pos, 30, 1), noise(pos, 1.5, 2)

    k = mat == mats.index("brass")
    col[k] *= (1 + .05 * big[k] + .02 * noise(pos[k], 5, 6))[:, None]
    rough[k] += .03 * noise(pos[k], 3, 7) + .04 * big[k]

    k = mat == mats.index("wood")
    along = np.where(s[k, None], np.array([.05, 1, 1], np.float32), np.array([1, 1, .05], np.float32))
    g = noise(pos[k] * along, 1.1, 8) * .6 + noise(pos[k] * along, 4, 9) * .4
    col[k] *= (1 + .3 * g + .1 * big[k])[:, None]
    rough[k] += .08 * g
    h[k] = .03 * g

    k = mat == mats.index("ceramic")
    drip = step(150, 200, pos[k, 2] + 18 * noise(np.stack([ang[k] * 40, ang[k] * 0 + 1, ang[k] * 0], 1), 9, 10) + 8 * big[k])
    col[k] += drip[:, None] * (srgb(66, 34, 16) - col[k])
    col[k] *= (1 + .12 * noise(pos[k], 9, 11) + .05 * fine[k])[:, None]
    rough[k] += .04 * noise(pos[k], 6, 12)

    k = mat == mats.index("glass")
    c, r, hh = col[k], rough[k], h[k]
    leaded(pos[k], c, r, hh)
    col[k], rough[k], h[k] = c, r, hh

    # the fabric shades: the table lamp's is pleated, the floor lamp's plain linen
    for li, (z0, z1, _, _) in ((1, L.T_SHADE), (2, L.F_SHADE)):
        for name in ("fabric", "lining"):
            k = (mat == mats.index(name)) & (lamp == li)
            z = pos[k, 2]
            trim = (1 - step(L.TRIM - .8, L.TRIM + .2, np.minimum(z - z0, z1 - z))) * (name == "fabric")
            if li == 1:
                ph = (ang[k] / (2 * math.pi) * L.T_PLEATS) % 1
                tri = np.abs(2 * ph - 1)
                c = col[k] * (.8 + .2 * tri)[:, None]
                hh = 1.1 * tri * (1 - trim)
            else:
                rr = np.hypot(pos[k, 0], pos[k, 1])
                q = np.stack([ang[k] * rr, z, z * 0], 1)
                slub = noise(q * np.array([.06, 1, 1], np.float32), .9, 20)
                warp = noise(q * np.array([1, .08, 1], np.float32), .9, 21)
                c = col[k] * (1 + .07 * slub + .05 * warp)[:, None]
                hh = .05 * (slub + warp)
            c = c * (1 + .03 * fine[k])[:, None]
            col[k] = c + trim[:, None] * (TRIM * (1 + .05 * fine[k])[:, None] - c)
            h[k] = hh + .35 * trim

    k = mat == mats.index("opal")
    col[k] *= (1 + .04 * big[k])[:, None]
    k = mat == mats.index("black")
    rough[k] += .05 * fine[k]
    return col, np.clip(rough, .05, 1), metal, h, aoe, t["obj"][tid] % 2 == 1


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
    ao2 = np.where(ao2 <= 0, 1, ao2)
    ao2 = np.where(full(glow.astype(np.float32)) > .5, 1, ao2)
    C = full(col) * (ao2 ** full(aoe))[..., None]
    grown = dilate(mask.astype(np.float32), mask, 10) > 0
    C = half(fill(C, grown))
    orm = np.stack([half(ao2), half(full(rough)), half(full(metal))], -1)
    out = os.path.join(HERE, "textures")
    sv = lambda a, n: Image.fromarray((np.clip(a, 0, 1) * 255 + .5).astype(np.uint8)).save(os.path.join(out, n), optimize=True)
    sv(C, "reclamps_basecolor.png")
    sv(orm, "reclamps_orm.png")
    sv(nm * .5 + .5, "reclamps_normal.png")


main()
