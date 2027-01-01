"""Paint the rec room shell's textures into textures/:
  uv run --no-project --with pillow --with numpy python shell_textures.py [carpet,panel,ceiling,wood]
The pine is the desk's: its painter's Wood is used here, and stained for the dark wood."""

import math
import os
import sys
import types

import numpy as np
from PIL import Image

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import shell_layout as SL

OUT = os.path.join(HERE, "textures")
ONLY = sys.argv[1].split(",") if len(sys.argv) > 1 else ["carpet", "panel", "ceiling", "wood"]
F32 = np.float32
DARK = np.array((0.29, 0.172, 0.09), F32)  # sRGB #4a2c17


def save(a, name):
    Image.fromarray((np.clip(a, 0, 1) * 255 + 0.5).astype(np.uint8)).save(os.path.join(OUT, name), optimize=True)


def fnoise(n, lo, hi, seed, ax=1.0, ay=1.0, power=0.0):
    """Tiling noise with wavelengths of n/hi to n/lo pixels; ax and ay stretch it. Unit variance."""
    rng = np.random.default_rng(seed)
    f = np.fft.fft2(rng.standard_normal((n, n)))
    fy, fx = np.meshgrid(np.fft.fftfreq(n) * n, np.fft.fftfreq(n) * n, indexing="ij")
    r = np.hypot(fx * ax, fy * ay)
    m = ((r >= lo) & (r <= hi)) * np.maximum(r, 1) ** power
    a = np.fft.ifft2(f * m).real
    return (a / a.std()).astype(F32)


def normal(h, mpp, strength=1.0):
    """h and mpp in mm. Tiling."""
    gx = (np.roll(h, -1, 1) - np.roll(h, 1, 1)) / (2 * mpp) * strength
    gy = (np.roll(h, -1, 0) - np.roll(h, 1, 0)) / (2 * mpp) * strength
    nm = np.stack([-gx, gy, np.ones_like(h)], -1)
    return nm / np.linalg.norm(nm, axis=-1, keepdims=True) * 0.5 + 0.5


def orm(ao, rough):
    return np.stack([np.broadcast_to(ao, rough.shape), rough, np.zeros_like(rough)], -1)


def carpet():
    n = 2048
    tuft = fnoise(n, 130, 380, 1)
    fibre = fnoise(n, 380, 900, 2)
    mid = fnoise(n, 14, 70, 3, power=-0.5)
    large = fnoise(n, 2, 9, 4)
    lay = fnoise(n, 30, 160, 5, ax=0.45)  # the pile lying one way in streaks
    h = 0.62 * tuft + 0.34 * fibre + 0.10 * mid + 0.12 * lay
    v = 1 + 0.30 * np.tanh(0.8 * h) + 0.035 * large + 0.02 * mid
    base = np.array((0.535, 0.285, 0.11), F32)
    col = base * v[..., None]
    hue = fnoise(n, 60, 300, 6)
    col[..., 1] *= 1 + 0.05 * hue - 0.06 * np.clip(-h, 0, 2)
    col[..., 2] *= 1 + 0.10 * hue - 0.10 * np.clip(-h, 0, 2)
    light = np.clip(fibre * tuft - 1.2, 0, 1)[..., None]  # single fibres that catch the light
    col = col + light * np.array((0.16, 0.11, 0.05), F32)
    save(col, "shell_carpet_basecolor.png")
    save(normal(h * 1.6, n and SL.CARPET_TILE * 1000 / n), "shell_carpet_normal.png")
    save(orm(np.clip(0.88 + 0.12 * np.tanh(h), 0, 1), np.full((n, n), 0.96, F32)), "shell_carpet_orm.png")
    print("carpet mean", (col.reshape(-1, 3).mean(0) * 255).round())


def panel():
    n = 2048
    mpp = SL.PANEL_TILE * 1000 / n
    x = (np.arange(n, dtype=F32) + 0.5) * mpp
    edges = []
    for s, sheet in enumerate(SL.PANEL_SHEETS):
        e = 1220.0 * s
        for w in sheet:
            edges.append(e)
            e += w
    edges.append(2440.0)
    e = np.array(edges, F32)
    k = np.clip(np.searchsorted(e, x, "right") - 1, 0, len(e) - 2)
    d = np.minimum(x - e[k], e[k + 1] - x)  # mm to the nearest groove's middle
    rng = np.random.default_rng(11)
    # each strip between grooves is printed as a board of its own
    grain = np.zeros((n, n), F32)
    fine = fnoise(n, 60, 700, 12, ay=90, power=-0.6)
    broad = fnoise(n, 8, 60, 13, ay=26, power=-0.3)
    cath = fnoise(n, 3, 24, 14, ay=7)
    shift = rng.integers(0, n, len(e))
    for i in range(len(e) - 1):
        c = np.nonzero(k == i)[0]
        grain[:, c] = np.roll(0.55 * fine + 0.45 * broad, (int(shift[i]), int(shift[i]) * 7), (0, 1))[:, c]
    rings = np.sin(7.0 * cath + 2.2 * broad)  # the flat-sawn figure
    tone = (rng.uniform(0.90, 1.10, len(e))[k]).astype(F32)
    v = tone[None, :] * (1 + 0.13 * grain + 0.045 * rings * (0.5 + 0.5 * fnoise(n, 2, 8, 15)))
    pore = np.clip(fnoise(n, 200, 1000, 16, ay=25) - 1.3, 0, 2)
    v = v * (1 - 0.10 * pore)
    base = np.array((0.445, 0.275, 0.16), F32)
    col = base * v[..., None]
    col[..., 2] *= (1 - 0.10 * (v - 1))
    col[..., 0] *= (1 + 0.04 * (v - 1))
    g = np.clip(1 - d / 3.0, 0, 1)  # a groove 6 mm wide
    gs = g * g * (3 - 2 * g)
    col = col * (1 - 0.72 * gs)[None, :, None]
    h = -1.6 * gs[None, :] + 0.03 * grain
    rough = 0.44 + 0.07 * grain + 0.4 * gs[None, :] + 0.15 * pore
    save(col, "shell_panel_basecolor.png")
    save(normal(np.broadcast_to(h, (n, n)), mpp), "shell_panel_normal.png")
    save(orm(np.broadcast_to(1 - 0.5 * gs[None, :], (n, n)), np.clip(rough, 0, 1).astype(F32)), "shell_panel_orm.png")
    print("panel mean", (col.reshape(-1, 3).mean(0) * 255).round())


def ceiling():
    n = 1024
    mpp = SL.CEIL_TILE * 1000 / n
    t = n // 2
    i = np.arange(n)
    dd = np.minimum(i % t, t - i % t) * mpp  # mm to the grid's line
    dx, dy = np.meshgrid(dd, dd)
    d = np.minimum(dx, dy)
    bar = d < 12
    base = np.array((0.815, 0.76, 0.63), F32)
    speck = fnoise(n, 100, 500, 21)
    blot = fnoise(n, 2, 12, 22)
    fis = np.maximum(fnoise(n, 40, 400, 23, ax=0.18), fnoise(n, 40, 400, 24, ay=0.18))
    pit = np.clip((fis - 1.75) * 2.5, 0, 1) + np.clip((fnoise(n, 150, 500, 25) - 2.1) * 3, 0, 1)
    pit = np.clip(pit, 0, 1) * ~bar
    v = 1 + 0.025 * speck + 0.01 * blot
    col = base * v[..., None] * (1 - 0.5 * pit[..., None])
    edge = np.clip(1 - np.abs(d - 13.5) / 2.2, 0, 1)  # the shadow where a tile drops below the grid
    col = col * (1 - 0.35 * edge[..., None])
    col[bar] = np.array((0.74, 0.69, 0.575), F32) * (1 + 0.012 * speck[bar, None])
    h = np.where(bar, 0.0, -0.8 * np.clip((d - 12) / 3, 0, 1) - 0.7 * pit + 0.05 * speck)
    rough = np.where(bar, 0.5, 0.92).astype(F32)
    save(col, "shell_ceiling_basecolor.png")
    save(normal(h.astype(F32), mpp), "shell_ceiling_normal.png")
    save(orm((1 - 0.4 * pit - 0.2 * edge).astype(F32), rough), "shell_ceiling_orm.png")
    print("ceiling mean", (col.reshape(-1, 3).mean(0) * 255).round())


def desk_wood():
    """The desk painter's Wood, without its boards."""
    path = os.path.join(HERE, "..", "desk", "make_textures.py")
    src = open(path).read().split("\nBOARD = {")[0]
    keep = sys.modules.get("layout")
    sys.modules["layout"] = types.SimpleNamespace(SIZE=SL.ATLAS, BOARDS=[], KNOBS=[])
    argv, sys.argv = sys.argv, [path, OUT]
    ns = {"__file__": path, "__name__": "desk_painter"}
    exec(compile(src, path, "exec"), ns)
    sys.argv = argv
    sys.modules.pop("layout")
    if keep:
        sys.modules["layout"] = keep
    return ns["Wood"]


def wood():
    Wood = desk_wood()
    n = SL.ATLAS
    col = np.empty((n, n, 3), F32)
    col[:] = (0.75, 0.55, 0.30)
    H, rough, ao = np.zeros((n, n), F32), np.full((n, n), 0.4, F32), np.ones((n, n), F32)
    mppm = np.ones((n, n), F32)

    def pine(name, ln, w, A, C):
        wd = Wood(name, (0, ln, 0, w, 0, 18), "x", "pine")
        return wd.paint(A.astype(F32), C.astype(F32), np.full(A.shape, 18, F32))

    def stain(c):
        lum = c @ np.array((0.3, 0.55, 0.15), F32)
        r = (lum / lum.mean()) ** 1.7
        out = DARK * r[..., None]
        out[..., 0] *= 1 + 0.06 * (r - 1)
        return out

    def rect(name):
        x, y, w, h = SL.REGIONS[name]
        jj, ii = np.meshgrid(np.arange(h, dtype=F32) + 0.5, np.arange(w, dtype=F32) + 0.5, indexing="ij")
        return (slice(y, y + h), slice(x, x + w)), ii, jj

    # strips, 1 mm a pixel, grain along x
    for name, dark in (("light", False), ("dark", True)):
        sl, ii, jj = rect(name)
        c, h, r = pine("strip_" + name, n, ii.shape[0], ii, jj)
        col[sl], H[sl], rough[sl] = (stain(c), h, r + 0.12) if dark else (c, h, r)
    sl, ii, jj = rect("black")
    col[sl], rough[sl] = (0.045, 0.03, 0.022), 0.9

    # the cupboard doors: stiles, rails and a sunk panel
    for i, (a, b) in enumerate(SL.doors()):
        name = "door%d" % (i + 1)
        sl, ii, jj = rect(name)
        mpp = 1000 / SL.DOOR_PX
        x = ii * mpp  # mm from the hinge edge
        tb = (SL.door_top(b) - SL.DOOR_Z0) * 1000
        z = tb - jj * mpp  # mm over the door's bottom
        wmm = (b - a) * 1000
        top = tb - (wmm - x) * SL.SLOPE  # the sloped top edge over x
        fr, ft, ch = SL.FRAME * 1000, SL.FRAME_TOP * 1000, SL.CHAMFER * 1000
        cos = 1 / math.hypot(1, SL.SLOPE)
        parts = [
            ("panel", np.ones_like(x, bool), z, x, 2400, wmm),
            ("bottom", z < fr, x, z, wmm, fr),
            ("top", z > top - ft, x / cos, (top - z) * cos, wmm / cos + 50, ft),
            ("left", x < fr, z, x, 2400, fr),
            ("right", x > wmm - fr, z, x - (wmm - fr), 2400, fr),
        ]
        c = np.zeros(x.shape + (3,), F32)
        h, r = np.zeros_like(x), np.zeros_like(x)
        ident = np.zeros(x.shape, np.int8)
        for k, (pn, m, A, C, ln, w) in enumerate(parts):
            pc, ph, pr = pine("%s_%s" % (name, pn), ln, max(w, 20), np.maximum(A, 0), np.clip(C, 0, w))
            c[m], h[m], r[m] = pc[m], ph[m], pr[m]
            ident[m] = k
        joint = (ident != np.roll(ident, 1, 0)) | (ident != np.roll(ident, 1, 1))
        # distance into the panel from the frame's inner edge, mm
        din = np.minimum(np.minimum(x - fr, wmm - fr - x), np.minimum(z - fr, (top - ft - z) * cos))
        sunk = np.clip(din / ch, 0, 1)
        h = h - SL.PANEL_IN * 1000 * sunk
        shade = np.where(din > 0, 0.62 + 0.38 * np.clip(din / 22, 0, 1) ** 0.6, 1.0)
        c = c * shade[..., None]
        c[joint & (din < 0)] *= 0.72
        col[sl], H[sl], rough[sl], ao[sl], mppm[sl] = c, h, r, shade, mpp

    # the door at the top of the stair: a flush slab
    sl, ii, jj = rect("updoor")
    mpp = 1000 / SL.UP_DOOR_PX
    c, h, r = pine("updoor", 2100, 820, (jj.max() - jj) * mpp, ii * mpp)
    col[sl], H[sl], rough[sl], mppm[sl] = c, h, r, mpp

    gx = (np.roll(H, -1, 1) - np.roll(H, 1, 1)) / (2 * mppm)
    gy = (np.roll(H, -1, 0) - np.roll(H, 1, 0)) / (2 * mppm)
    gx, gy = np.clip(gx, -1.5, 1.5), np.clip(gy, -1.5, 1.5)
    nm = np.stack([-gx, gy, np.ones_like(H)], -1)
    nm /= np.linalg.norm(nm, axis=-1, keepdims=True)
    save(col, "shell_wood_basecolor.png")
    save(nm * 0.5 + 0.5, "shell_wood_normal.png")
    save(orm(ao, np.clip(rough, 0, 1)), "shell_wood_orm.png")
    x, y, w, hh = SL.REGIONS["dark"]
    print("dark mean", (col[y:y + hh].reshape(-1, 3).mean(0) * 255).round())


os.makedirs(OUT, exist_ok=True)
for name in ONLY:
    {"carpet": carpet, "panel": panel, "ceiling": ceiling, "wood": wood}[name]()
