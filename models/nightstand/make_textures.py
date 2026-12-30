"""Paint the nightstand's textures: python -B make_textures.py <workdir>  (needs pillow and numpy)"""

import os
import sys

import numpy as np
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import layout as L

WORK = sys.argv[1]
N, SS = L.SIZE, 2
M = N * SS
F = np.float32
rng = np.random.default_rng(7)
srgb = lambda *c: np.array(c, F) / 255
WHITE, BLUE, TEAL = srgb(204, 206, 201), srgb(150, 168, 180), srgb(56, 90, 104)
INSIDE = WHITE * .72  # what is seen through the gaps round the drawers
BLACK, GOLD = srgb(14, 14, 13), srgb(176, 142, 62)
APART = ("Side", "Back", "Floor", "Label", "In")


def noise(cells, amp):
    a = rng.random((cells, cells)).astype(F)
    im = Image.fromarray((a * 255).astype(np.uint8)).resize((M, M), Image.BICUBIC)
    return (np.asarray(im, F) / 255 - .5) * 2 * amp


def half(a):
    return a.reshape(N, SS, N, SS, *a.shape[2:]).mean((1, 3))


def main():
    rects, scale = L.pack()
    col = np.empty((M, M, 3), F)
    col[:] = WHITE
    H, rough, mpp = np.zeros((M, M), F), np.full((M, M), .15, F), np.ones((M, M), F)
    cover, apart = np.zeros((M, M), bool), np.zeros((M, M), bool)
    yy, xx = np.mgrid[0:M, 0:M].astype(F)
    for (name, face), r in rects.items():
        w, h = r.size()
        sl = (slice(r.y * SS, (r.y + h) * SS), slice(r.x * SS, (r.x + w) * SS))
        p, q = r.mm((xx[sl] + .5) / SS, (yy[sl] + .5) / SS)
        kind = name.split("_")[0]
        cls = L.faces()[name, face][2]
        c = np.empty(p.shape + (3,), F)
        hh, ro = np.zeros(p.shape, F), .15
        if kind == "Shell":
            c[:] = WHITE
            if face == "sweep":  # the reveal between base and body is in shadow
                tt = L.sweep_uv()[1]
                c[(q > tt[3] + .5) & (q < tt[6] - .5)] *= .3
        elif kind == "In":
            c[:], ro = INSIDE, .35
        elif kind == "Label":
            c[:] = TEAL
            d = np.hypot(p - L.LABEL / 2, q - L.LABEL / 2)
            c[d < 21] = GOLD
            c[d < 19.6] = BLACK
            c[(d < 16.5) & (d > 15.9)] = GOLD
            ro = np.where(d < 21, .35, .2)
        elif cls == "box":
            c[:], ro = TEAL, .2
        else:
            c[:] = BLUE
        col[sl], H[sl], rough[sl] = c, hh, ro
        mpp[sl], cover[sl] = r.mpp / SS, True
        apart[sl] = kind in APART or (kind == "Front" and face != "y-")
    # age: faint yellowing in patches, smudges in the gloss, hairline scuffs
    warm = noise(6, 1) + noise(17, .5)
    col *= 1 + np.stack([.004 * warm, .002 * warm, -.008 * warm], -1)
    col *= (1 + noise(160, .004) + noise(40, .004))[..., None]
    rough += np.clip(noise(9, .03) + noise(31, .02) + noise(240, .01), -.04, .06)
    scuff = Image.new("L", (M, M), 0)
    from PIL import ImageDraw
    dr = ImageDraw.Draw(scuff)
    for _ in range(260):
        x, y, a, l = rng.random() * M, rng.random() * M, rng.random() * 6.28, 6 + rng.random() * 50
        dr.line([(x, y), (x + l * np.cos(a), y + l * np.sin(a))], fill=int(90 + 120 * rng.random()), width=1)
    scuff = np.asarray(scuff, F) / 255
    rough += .08 * scuff
    col *= (1 - .03 * scuff)[..., None]
    H += noise(300, .004) - .01 * scuff
    gx = (np.roll(H, -1, 1) - np.roll(H, 1, 1)) / (2 * mpp)
    gy = (np.roll(H, -1, 0) - np.roll(H, 1, 0)) / (2 * mpp)
    nm = np.stack([-gx, gy, np.ones_like(H)], -1)
    nm[~cover] = (0, 0, 1)
    nm = half(nm / np.linalg.norm(nm, axis=-1, keepdims=True))
    nm /= np.linalg.norm(nm, axis=-1, keepdims=True)
    shut = np.load(os.path.join(WORK, "ao_shut.npy"))[::-1]
    ap = np.load(os.path.join(WORK, "ao_apart.npy"))[::-1]
    ao = np.where(half(apart.astype(F)) > .5, ap, shut)
    ao = np.where(half(cover.astype(F)) > 0, np.clip(ao, 0, 1), 1).astype(F)
    C = half(col) * (np.maximum(ao, .02) ** .35)[..., None]
    orm = np.stack([ao, np.clip(half(rough), .06, 1), np.zeros_like(ao)], -1)
    out = os.path.join(HERE, "textures")
    sv = lambda a, n: Image.fromarray((np.clip(a, 0, 1) * 255 + .5).astype(np.uint8)).save(os.path.join(out, n), optimize=True)
    sv(C, "nightstand_basecolor.png")
    sv(orm, "nightstand_orm.png")
    sv(nm * .5 + .5, "nightstand_normal.png")
    print("atlas scale %.3f, covered %.0f%%" % (scale, 100 * cover.mean()))


main()
