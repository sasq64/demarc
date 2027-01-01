"""Paint the tables' textures: python3 make_textures.py <workdir>
The wood is a solid texture: a board's faces, edges and end grain are cut from
the same staves. Walnut-stained, its mean colour is layout.BASE."""

import os
import sys
import zlib

import numpy as np
from PIL import Image

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import layout as L

WORK = sys.argv[1]
N, SS = L.SIZE, 2
F = np.float32

# sRGB fractions; the whole is scaled afterwards so that its mean is L.BASE
EARLY, LATE = np.array((.38, .235, .125), F), np.array((.24, .138, .07), F)
WORN = np.array((.50, .33, .18), F)
DUST = np.array((.30, .22, .15), F)


def smooth(e0, e1, x):
    t = np.clip((x - e0) / (e1 - e0), 0, 1)
    return t * t * (3 - 2 * t)


def _hash(ix, iy, iz, seed):
    h = ix * np.uint32(374761393) + iy * np.uint32(668265263) + iz * np.uint32(2147483647) + np.uint32(seed * 144665 & 0xffffffff)
    h = (h ^ (h >> np.uint32(13))) * np.uint32(1274126177)
    h ^= h >> np.uint32(16)
    return (h & np.uint32(0xffffff)).astype(F) / F(0xffffff)


def noise(x, y=0.0, z=0.0, seed=0):
    """Value noise in 0..1."""
    x, y, z = np.broadcast_arrays(np.asarray(x, F), np.asarray(y, F), np.asarray(z, F))
    fl = [np.floor(v) for v in (x, y, z)]
    fr = [v - f for v, f in zip((x, y, z), fl)]
    fr = [f * f * (3 - 2 * f) for f in fr]
    i = [f.astype(np.int64).astype(np.uint32) for f in fl]
    one = np.uint32(1)
    out = 0
    for dx in (0, 1):
        for dy in (0, 1):
            for dz in (0, 1):
                w = (fr[0] if dx else 1 - fr[0]) * (fr[1] if dy else 1 - fr[1]) * (fr[2] if dz else 1 - fr[2])
                out = out + w * _hash(i[0] + one * np.uint32(dx), i[1] + one * np.uint32(dy), i[2] + one * np.uint32(dz), seed)
    return out


class Wood:
    def __init__(s, name, box, grain):
        s.seed = zlib.crc32(name.encode()) % 100003
        rng = np.random.default_rng(s.seed)
        g = "xyz".index(grain)
        o = [i for i in range(3) if i != g]
        ext = [box[2 * i + 1] - box[2 * i] for i in o]
        if ext[0] < ext[1]:
            o.reverse()
            ext.reverse()
        s.g, s.axes, s.lo = g, (g, o[0], o[1]), [box[0], box[2], box[4]]
        s.len, s.w, s.t = box[2 * g + 1] - box[2 * g], ext[0], ext[1]
        edges = [0.0]
        if s.w > 170:  # glued of staves
            n = max(2, round(s.w / rng.uniform(105, 135)))
            ws = rng.uniform(.8, 1.2, n)
            edges = list(np.concatenate([[0], np.cumsum(ws / ws.sum() * s.w)]))[:-1]
        s.edges = np.array(edges, F)
        n = len(edges)
        wid = np.diff(np.append(s.edges, F(s.w)))
        s.pc = (s.edges + wid / 2 + rng.uniform(-.9, .9, n) * wid).astype(F)
        s.pt = (s.t / 2 + rng.choice((-1, 1), n) * (s.t / 2 + rng.uniform(20, 90, n))).astype(F)
        s.slope = (rng.choice((-1, 1), n) * rng.uniform(.01, .05, n)).astype(F)
        s.ring = rng.uniform(4.2, 6.5, n).astype(F)
        s.tone = rng.uniform(.88, 1.10, n).astype(F)
        s.hue = rng.uniform(-1, 1, n).astype(F)
        s.contrast = rng.uniform(.65, 1.0, n).astype(F)
        s.a0 = rng.uniform(0, 4000, n).astype(F)

    def local(s, pos):
        return [pos[i] - s.lo[i] for i in s.axes]

    def paint(s, A, C, T, end):
        """Colour, height in mm and roughness at board coordinates in mm."""
        sd = s.seed
        k = np.clip(np.searchsorted(s.edges, C, "right") - 1, 0, len(s.edges) - 1)
        aa = A + s.a0[k]
        pc = s.pc[k] + 14 * (noise(aa / 420, k * 7.3, seed=sd) - .5)
        pt = s.pt[k] + s.slope[k] * (A - s.len / 2) + 40 * (noise(aa / 700, k * 5.1 + 40, seed=sd + 1) - .5)
        r = np.hypot(C - pc, T - pt)
        r = r + 3.0 * (noise(aa / 280, C / 18, T / 18, sd + 2) - .5) + .8 * (noise(aa / 60, C / 4, T / 4, sd + 3) - .5)
        x = r / s.ring[k] + .8 * noise(r / 30, k * 3.7, seed=sd + 4)
        f = x - np.floor(x)
        late = smooth(.30, .92, f) * smooth(1.0, .95, f)
        col = EARLY + (LATE - EARLY) * (late * s.contrast[k])[..., None]
        v = s.tone[k] * (1 + .14 * (noise(aa / 220, C / 40, T / 40, sd + 5) - .5))
        v = v * (1 + .12 * (noise(aa / 110, C / 2.4, T / 2.4, sd + 8) - .5))
        pore = smooth(.66, .9, noise(aa / 28, C / 1.1, T / 1.1, sd + 6))
        v = v * (1 - .20 * pore)
        col = col * v[..., None] * (1 + s.hue[k][..., None] * np.array((.0, -.02, -.06), F))
        h = .015 * late - .02 * pore
        rough = L.ROUGH - .03 + .06 * late + .10 * pore + .06 * (noise(aa / 150, C / 60, T / 60, sd + 9) - .5)
        if len(s.edges) > 1:
            e1 = np.append(s.edges, F(s.w))
            d = np.minimum(np.where(k == 0, 99, np.abs(C - e1[k])), np.where(k == len(s.edges) - 1, 99, np.abs(C - e1[k + 1])))
            seam = smooth(1.3, .2, d)
            col = col * (1 - .22 * seam[..., None])
            h = h - .10 * seam
        if end:  # the stain soaks into end grain
            col = col * (.74 + .10 * noise(A / .8, C / .8, T / .8, sd + 7))[..., None]
            rough = rough + .12
        return col, h, rough


def main():
    rects, scale = L.pack()
    ao = np.load(os.path.join(WORK, "ao.npy"))[::-1]
    col = np.zeros((N, N, 3), F)
    hgt = np.zeros((N, N), F)
    rgh = np.full((N, N), L.ROUGH, F)
    wear = np.zeros((N, N), F)
    mpp = np.ones((N, N), F)
    done = np.zeros((N, N), bool)
    boards = {b[0]: b for b in L.BOARDS}
    woods = {n: Wood(n, b[2], b[3]) for n, b in boards.items()}
    tot, cnt = np.zeros(3), 0
    for (name, face), r in rects.items():
        _, node, box, grain, o, cls = boards[name]
        wd = woods[name]
        w, h = r.size()
        cg, rg = np.meshgrid(r.x + (np.arange(w * SS, dtype=F) + .5) / SS, r.y + (np.arange(h * SS, dtype=F) + .5) / SS)
        p, q = r.mm(cg, rg)
        i, j = L.AXES[face[0]]
        t = 3 - i - j
        pos = [None] * 3
        pos[i], pos[j] = box[2 * i] + p, box[2 * j] + q
        pos[t] = np.full_like(p, box[2 * t + 1] if face[1] == "+" else box[2 * t])
        A, C, T = wd.local(pos)
        c, hh, rr = wd.paint(A, C, T, t == wd.g)
        # lacquer worn thin on exposed edges, dust and knocks at the floor
        P, Q = r.P, r.Q
        reach = max(o["edge"], o["corner"] * .6, 2.0) * 1.5
        d = np.full_like(p, 99.0)
        for dist, ax, sg in ((p, i, "-"), (P - p, i, "+"), (q, j, "-"), (Q - q, j, "+")):
            if cls.get("xyz"[ax] + sg, "mid") != "skip":
                d = np.minimum(d, dist)
        wn = noise(pos[0] / 35, pos[1] / 35, pos[2] / 35, wd.seed + 20) * .7 + noise(pos[0] / 6, pos[1] / 6, pos[2] / 6, wd.seed + 21) * .5
        wr = smooth(reach, 0, d) * np.clip(wn * 1.7 - .3, 0, 1) * o["wear"] * (.45 if t == wd.g else 1)
        if cls[face] == "top":
            wr = np.maximum(wr, .5 * smooth(.62, .8, noise(pos[0] / 160, pos[1] / 160, 3.3, wd.seed + 22)) * noise(pos[0] / 9, pos[1] / 9, 1.1, wd.seed + 23))
        c = c + (WORN * (c / c.mean()) ** .5 - c) * (wr * .6)[..., None]
        rr = rr + .18 * wr
        if face[0] != "z" and box[4] < 1:
            foot = smooth(60, 0, pos[2]) * noise(pos[0] / 12, pos[1] / 12, pos[2] / 5, wd.seed + 24)
            c = c + (DUST - c) * (.35 * foot)[..., None]
            rr = rr + .2 * foot
        ds = lambda a: a.reshape(h, SS, w, SS, *a.shape[2:]).mean((1, 3))
        sl = (slice(r.y, r.y + h), slice(r.x, r.x + w))
        c = ds(c)
        col[sl], hgt[sl], rgh[sl], wear[sl], mpp[sl], done[sl] = c, ds(hh), ds(rr), ds(wr), r.mpp, True
        if cls[face] in ("top", "hi"):
            tot += c.reshape(-1, 3).sum(0)
            cnt += c.shape[0] * c.shape[1]
    base = np.array(L.BASE, F) / 255
    col *= base / (tot / cnt)
    col[~done] = base
    aof = np.where(done, ao, 1.0).astype(F)
    col *= (.78 + .22 * aof ** .8)[..., None]
    gy, gx = np.gradient(hgt)
    k = 1.2
    nx, ny = -gx / mpp * k, gy / mpp * k
    nx[~done], ny[~done] = 0, 0
    nz = 1 / np.sqrt(nx * nx + ny * ny + 1)
    nrm = np.stack([nx * nz, ny * nz, nz], -1) * .5 + .5
    orm = np.stack([aof, np.clip(rgh, .2, .95), np.zeros_like(aof)], -1)
    out = os.path.join(HERE, "textures")
    os.makedirs(out, exist_ok=True)
    for name, a in (("basecolor", col), ("normal", nrm), ("orm", orm)):
        Image.fromarray((np.clip(a, 0, 1) * 255 + .5).astype(np.uint8)).save(os.path.join(out, f"rectables_{name}.png"))
    m = col[done].mean(0) * 255
    print("scale %.3f, mean colour #%02x%02x%02x, roughness %.3f" % (scale, *[int(round(v)) for v in m], rgh[done].mean()))


main()
