"""Paint the bin's atlas: the profile along V and the turn along U, as layout.py has them, with the occlusion
build_trashcan.py baked.
  uv run --no-project --with pillow --with numpy python -B make_textures.py <workdir>"""

import os
import sys

import numpy as np
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True
sys.path.insert(0, HERE)
import layout as L

WORK = sys.argv[1]
OUT = 512
S = 2 * OUT
srgb = lambda *c: np.array(c, np.float32) / 255
RED, STEEL, SCUFF = srgb(150, 30, 28), srgb(74, 66, 62), srgb(186, 92, 84)
ROUGH, ROUGH_IN = 0.45, 0.6
rng = np.random.default_rng(7)


def noise(sx, sy):
    """Unit noise, blurred by sx and sy texels, that wraps."""
    f = np.fft.fft2(rng.standard_normal((S, S)))
    ky, kx = np.meshgrid(np.fft.fftfreq(S), np.fft.fftfreq(S), indexing="ij")
    a = np.fft.ifft2(f * np.exp(-2 * np.pi ** 2 * ((kx * sx) ** 2 + (ky * sy) ** 2))).real
    return (a / a.std()).astype(np.float32)


def half(a):
    return (a[::2, ::2] + a[1::2, ::2] + a[::2, 1::2] + a[1::2, 1::2]) / 4


def main():
    vs = np.array(L.vs())
    v = 1 - (np.arange(S) + .5) / S
    z = np.interp(v, vs, [p[1] for p in L.PROFILE])[:, None]
    seg = np.clip(np.searchsorted(vs, v) - 1, 0, len(vs) - 2)[:, None]
    inside = seg >= L.INSIDE - 1  # from the rim's top
    bottom = seg == len(vs) - 2
    x = (np.arange(S) + .5)[None, :]
    c0, c1 = L.U0 * S, L.U1 * S

    ao = np.clip(np.load(os.path.join(WORK, "ao.npy"))[::-1], 0, 1)
    n = ao.shape[0]  # what no face covers takes the nearest face's
    rows = np.clip(np.arange(n), int(np.ceil((1 - L.STRIP[1]) * n)), int((1 - L.STRIP[0]) * n) - 1)
    cols = np.clip(np.arange(n), int(np.ceil(L.U0 * n)), int(L.U1 * n) - 1)
    ao = ao[rows][:, cols] ** 0.6  # the bake is of a sky alone: in a room the inside is not that dark
    ao2 = np.asarray(Image.fromarray(ao).resize((S, S), Image.BILINEAR))
    print("occlusion: inside bottom %.2f, inside wall %.2f..%.2f, outside %.2f" % (
        ao2[bottom[:, 0]].mean(), ao2[(seg == 8)[:, 0]].min(), ao2[(seg == 8)[:, 0]].max(), ao2[(seg == 2)[:, 0]].mean()))

    col = np.ones((S, S, 3), np.float32) * RED * (1 + 0.04 * noise(40, 40) + 0.015 * noise(1.5, 1.5))[..., None]
    rough = np.full((S, S), ROUGH, np.float32) + 0.03 * noise(12, 12)
    col = np.where(inside[..., None], (col * 0.85 + col.mean(-1, keepdims=True) * 0.15) * 0.8, col)
    rough = np.where(inside, rough + ROUGH_IN - ROUGH, rough)
    height = np.zeros((S, S), np.float32)  # mm

    # knocks from shoes and the vacuum cleaner, low on the outside, and a few under the rim
    low = (~inside) & (z > 6) & (z < 170)
    scuff = np.clip((noise(22, 1.4) - 2.1) * 2, 0, 1) * low * np.clip((200 - z) / 150, 0, 1)
    scuff += np.clip((noise(14, 1.2) - 2.6) * 2, 0, 1) * ((~inside) & (z > 170) & (z < 288))
    col += (SCUFF - col) * (0.35 * scuff)[..., None]
    rough += 0.2 * scuff

    # chips to the steel along the rim and the foot
    edge = ((~inside) & ((z < 11) | (z > 289))) | (inside & (z > 294))
    chip = np.clip((noise(2.2, 2.2) + 0.8 * noise(30, 6) - 3.0) * 3, 0, 1) * edge
    col += (STEEL - col) * chip[..., None]
    rough += 0.25 * chip
    height -= 0.12 * chip

    # the seam of the sheet, where U wraps
    d = np.minimum(np.abs(x - c0), np.abs(x - c1)) * np.ones((S, 1))
    d[:, (x[0] < c0) | (x[0] > c1)] = 0
    seam = np.clip(1 - d / 2.5, 0, 1) * ~bottom
    col *= (1 - 0.22 * seam)[..., None]
    height -= 0.1 * seam

    col *= (ao2 ** 0.5)[..., None]
    gy, gx = np.gradient(height)
    nm = np.stack([-gx * 1.2, gy * 1.2, np.ones_like(gx)], -1)
    nm = half(nm)
    nm = nm / np.linalg.norm(nm, axis=-1, keepdims=True) * .5 + .5
    orm = np.stack([ao, half(rough), np.zeros((OUT, OUT), np.float32)], -1)
    out = os.path.join(HERE, "textures")
    sv = lambda a, name: Image.fromarray((np.clip(a, 0, 1) * 255 + .5).astype(np.uint8)).save(os.path.join(out, name), optimize=True)
    sv(half(col), "trashcan_basecolor.png")
    sv(orm, "trashcan_orm.png")
    sv(nm, "trashcan_normal.png")
    print("chips %.2f%% of the edges, scuffs %.2f%% of the outside" % (100 * (chip > .5)[edge[:, 0]].mean(), 100 * (scuff > .2)[low[:, 0]].mean()))


main()
