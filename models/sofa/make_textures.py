"""Paint the sofa's atlas around the occlusion build_sofa.py baked.
  uv run --no-project --with pillow --with numpy python make_textures.py <workdir>"""

import json
import os
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

sys.dont_write_bytecode = True
import layout as L

HERE = os.path.dirname(os.path.abspath(__file__))
WORK = sys.argv[1]
T = L.TEX
rng = np.random.default_rng(1980)
srgb = lambda *c: np.array(c, np.float32) / 255

RIDGE, GROOVE = srgb(203, 151, 56), srgb(118, 78, 22)  # the pile's crest and the ground between the wales
WALNUT, WALNUT_DARK = srgb(82, 49, 26), srgb(46, 26, 13)


def noise(h, w, cell):
    cy, cx = (cell, cell) if np.isscalar(cell) else cell
    g = rng.uniform(-1, 1, (max(2, int(h / cy) + 2), max(2, int(w / cx) + 2))).astype(np.float32)
    im = Image.fromarray(g).resize((int(g.shape[1] * cx), int(g.shape[0] * cy)), Image.BICUBIC)
    return np.asarray(im)[:h, :w]


def fbm(h, w, cell, octaves=4):
    cy, cx = (cell, cell) if np.isscalar(cell) else cell
    return sum(noise(h, w, (max(1.5, cy / 2 ** o), max(1.5, cx / 2 ** o))) / 2 ** o for o in range(octaves))


def blur(mask, r):
    return np.asarray(mask.filter(ImageFilter.GaussianBlur(r)), np.float32) / 255


info = json.load(open(os.path.join(WORK, "charts.json")))
y, x = np.mgrid[0:T, 0:T].astype(np.float32)

# Corduroy over the whole atlas: every cloth chart has its wales along v at the same pitch.
phase = x / L.WALE_PX
wale = np.abs(np.sin(np.pi * phase)) ** 0.55  # a round crest, a narrow furrow
px_m = 1.0 / L.DU
height = wale * L.WALE_DEPTH / px_m  # in pixels across the wales
height += 0.1 * noise(T, T, 1.5) * wale  # the pile
# the nap lies one way in patches, which reads as lighter and darker cloth
nap = fbm(T, T, (160, 60), 3)
shade = 1 + 0.07 * nap + 0.05 * noise(T, T, (5, 1.5)) * wale
base = (GROOVE + (RIDGE - GROOVE) * (wale ** 1.3)[..., None]) * shade[..., None]
rough = 0.95 - 0.1 * wale
metal = np.zeros((T, T), np.float32)

# Piping on the cushions' and the arm panels' seams.
mask = Image.new("L", (T, T), 0)
d = ImageDraw.Draw(mask)
for xa, ya, xb, yb, wide in info["pipes"]:
    d.line([(xa, ya), (xb, yb)], fill=255, width=max(2, round(wide)))
pipe = blur(mask, 0.8)
shadow = np.clip(blur(mask, 3.0) * 1.6 - pipe, 0, 1)
height = height * (1 - pipe) + pipe * 2.6 - 0.8 * shadow
cord = (GROOVE * 0.35 + RIDGE * 0.65) * (1 + 0.1 * noise(T, T, 2))[..., None]
base = base * (1 - pipe[..., None]) + cord * pipe[..., None]
base *= (1 - 0.3 * shadow)[..., None]

cloth = np.ones((T, T), bool)
for c in info["charts"]:
    if c["kind"] != "wood":
        continue
    x0, y0, w, h = c["rect"]
    s = (slice(y0, y0 + h), slice(x0, x0 + w))
    grain = fbm(h, w, (3, 260), 3)
    fig = 0.5 + 0.5 * np.sin(12 * fbm(h, w, (18, 500), 2) + grain)
    k = np.clip(0.45 + 0.35 * grain + 0.3 * (fig - 0.5), 0, 1)[..., None]
    base[s] = WALNUT * (1 - k) + WALNUT_DARK * k
    height[s] = 0.25 * grain
    rough[s] = 0.42 + 0.08 * k[..., 0]
    cloth[s] = False

ao = np.clip(np.load(os.path.join(WORK, "ao.npy")).astype(np.float32), 0, 1)
occ = np.clip(ao ** 0.9, 0.08, 1)
# dust and shade settle in the creases; where the cloth is open to the room it is rubbed lighter
base[cloth] *= (0.8 + 0.2 * ao[cloth] ** 0.7)[..., None]
base[cloth] *= (1 + 0.05 * np.clip(ao[cloth] - 0.85, 0, 1) / 0.15 * (0.5 + 0.5 * nap[cloth]))[..., None]

gy, gx = np.gradient(height)
n = np.stack([-gx, gy, np.ones_like(gx)], -1)
n /= np.linalg.norm(n, axis=-1, keepdims=True)
os.makedirs(os.path.join(HERE, "textures"), exist_ok=True)
save = lambda a, name: Image.fromarray((np.clip(a, 0, 1) * 255 + 0.5).astype(np.uint8)).save(os.path.join(HERE, "textures", name))
save(base, "sofa_basecolor.png")
save(n * 0.5 + 0.5, "sofa_normal.png")
save(np.stack([occ, rough, metal], -1), "sofa_orm.png")
