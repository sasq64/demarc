"""Paint the textures from the bakes of build_tv27.py's first stage: every texel
knows its place on the set (mm), its normal and what it is made of.
  make_textures.py <workdir>"""

import os
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFont

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import layout as L

WORK = sys.argv[1]
MATS = "wood_top wood_side silver dark glassedge panel grille badge display button key plinth back vent socket".split()
T = L.TEX
pos = (np.load(os.path.join(WORK, "pos.npy")) - .5) * 1000
nrm = np.load(os.path.join(WORK, "nrm.npy")) * 2 - 1
mid = np.rint(np.load(os.path.join(WORK, "id.npy")) * 32).astype(int) - 1
ao = np.clip(np.load(os.path.join(WORK, "ao.npy")), 0, 1)
nmap = np.load(os.path.join(WORK, "normal.npy"))
X, Y, Z = pos[..., 0], pos[..., 1], pos[..., 2]
rng = np.random.default_rng(7)


def noise(u, v, seed):
    """Value noise, period 256 cells."""
    g = np.random.default_rng(seed).random((256, 256)).astype(np.float32)
    iu, iv = np.floor(u).astype(int), np.floor(v).astype(int)
    fu, fv = u - iu, v - iv
    fu, fv = fu * fu * (3 - 2 * fu), fv * fv * (3 - 2 * fv)
    a, b = g[iu % 256, iv % 256], g[(iu + 1) % 256, iv % 256]
    c, d = g[iu % 256, (iv + 1) % 256], g[(iu + 1) % 256, (iv + 1) % 256]
    return (a + (b - a) * fu) * (1 - fv) + (c + (d - c) * fu) * fv


def font(size, bold=True):
    for f in ("/usr/share/fonts/liberation/LiberationSans-Bold.ttf", "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf",
              "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", "/usr/share/fonts/noto/NotoSans-Bold.ttf"):
        if os.path.exists(f):
            return ImageFont.truetype(f, size)
    return ImageFont.load_default(size)


def decal(box, px, draw_fn, bg):
    """A picture over a rectangle in mm, looked up by place: across, up."""
    a0, a1, z0, z1 = box
    im = Image.new("RGB", (int((a1 - a0) * px), int((z1 - z0) * px)), bg)
    draw_fn(ImageDraw.Draw(im), im.size, px)
    return np.asarray(im, np.float32) / 255, box, px


def sample(dec, a, z, m):
    im, (a0, a1, z0, z1), px = dec
    i = np.clip(((z1 - z[m]) * px).astype(int), 0, im.shape[0] - 1)
    j = np.clip(((a[m] - a0) * px).astype(int), 0, im.shape[1] - 1)
    return im[i, j]


def srgb(c):
    return np.array(c, np.float32) / 255


base = np.zeros((T, T, 3), np.float32) + srgb(L.WALNUT)
rough = np.full((T, T), .5, np.float32)


def put(m, c, r):
    base[m] = c if np.ndim(c) < 2 else c
    rough[m] = r if np.ndim(r) < 1 else r


# Walnut foil: grain along x on the top and the underside, front to back on the sides
for name in ("wood_top", "wood_side"):
    m = mid == MATS.index(name)
    along = X if name == "wood_top" else Y
    across = Y if name == "wood_top" else Z
    s = 11 if name == "wood_top" else 23
    warp = noise(along / 260, across / 55, s) * 60 + noise(along / 90, across / 18, s + 1) * 9
    bands = .5 + .5 * np.sin((across + warp) / 5.2)
    streak = noise(along / 70, across / 1.3, s + 2)
    pores = (noise(along / 14, across / .55, s + 3) > .8).astype(np.float32)
    t = np.clip(.15 + .5 * bands * noise(along / 400, across / 30, s + 4) + .45 * streak - .1, 0, 1)
    c = srgb(L.WALNUT_DARK)[None, None] * (1 - t[..., None]) + srgb(L.WALNUT)[None, None] * 1.08 * t[..., None]
    c = c * (1 - .28 * pores[..., None])
    base[m] = c[m]
    rough[m] = (.4 + .12 * pores)[m]

# Silver-metallic front: fine brushing across
m = mid == MATS.index("silver")
br = noise(X / 30, Z / .5, 31) - .5
c = srgb(L.SILVER)[None, None] * (1 + .07 * br[..., None])
trim = m & (Z > L.TRIM[0]) & (Z < L.TRIM[1]) & (np.abs(nrm[..., 1]) > .9) & (Y < L.FRONT + 1)
base[m] = c[m]
rough[m] = .42
base[trim] = srgb((186, 184, 178))
rough[trim] = .22
edge = m & (np.abs(nrm[..., 1]) > .9) & (Y < L.FRONT + 1) & (np.abs(Z - L.TRIM[0] + 1) < 1)
base[edge] = srgb((70, 68, 64))

put(mid == MATS.index("dark"), srgb((17, 16, 15)), .5)
put(mid == MATS.index("glassedge"), srgb((7, 8, 8)), .2)
put(mid == MATS.index("plinth"), srgb((14, 12, 11)), .6)
put(mid == MATS.index("key"), srgb((58, 56, 52)), .45)
put(mid == MATS.index("button"), srgb((44, 42, 40)), .35)
put(mid == MATS.index("display"), srgb((46, 5, 5)), .12)
put(mid == MATS.index("socket"), srgb((150, 148, 140)), .35)

# The black panel with its legends
m = mid == MATS.index("panel")


def panel(d, size, px):
    x0, z1 = L.PANEL[0], L.PANEL[3]
    f = font(int(2.2 * px))
    d.rectangle([(L.DISPLAY[0] - 1.2 - x0) * px, (z1 - L.DISPLAY[3] - 1.2) * px, (L.DISPLAY[1] + 1.2 - x0) * px, (z1 - L.DISPLAY[2] + 1.2) * px], outline=(90, 88, 84))
    d.text(((L.LED[0] - x0) * px, (z1 - L.LED[1] + 5.5) * px), "", fill=(200, 200, 195), font=f)


pd = decal(L.PANEL, 8, panel, (15, 14, 14))
base[m] = sample(pd, X, Z, m)
rough[m] = .3

# Speaker grille: slats, dark between them
m = mid == MATS.index("grille")
s = np.sin(2 * np.pi * Z / L.GRILLE_PITCH)
c = srgb(L.SILVER)[None, None] * (.12 + .88 * np.clip(.75 + 1.6 * s, 0, 1))[..., None]
base[m] = c[m]
rough[m] = .45

# Badge


def badge(d, size, px):
    w, h = size
    f = font(int(9.5 * px))
    d.text((6 * px, h / 2), "GRUNDIG", fill=(196, 194, 186), font=f, anchor="lm")
    g = font(int(7.5 * px))
    d.text((w - 6 * px, h / 2), "super color", fill=(196, 194, 186), font=g, anchor="rm")


m = mid == MATS.index("badge")
bd = decal(L.BADGE, 10, badge, (20, 19, 18))
base[m] = sample(bd, X, Z, m)
rough[m] = .3

# The back: brown-grey plastic, slots, a rating label
BACKC = srgb((40, 35, 31))
for name in ("back", "vent"):
    m = mid == MATS.index(name)
    c = BACKC[None, None] * (1 + .12 * (noise(X / 1.5, (Z + Y) / 1.5, 50) - .5))[..., None]
    base[m] = c[m]
    rough[m] = .7
m = (mid == MATS.index("vent")) & (Y > L.REAR_Y + 14) & (Y < L.BACK - 26)
s = np.sin(2 * np.pi * X / 10.0)
base[m] *= (.25 + .75 * np.clip(.9 + 1.4 * s, 0, 1))[m][:, None]
rear = (mid == MATS.index("back")) & (np.abs(Y - L.REAR_Y) < .5) & (nrm[..., 1] > .9)
slots = rear & (X > 236) & (X < 348) & (Z > 215) & (Z < 430) & (np.sin(2 * np.pi * Z / 12.0) < -.45)
slots |= rear & (X < -352 + 0) & False
base[slots] *= .22


def label(d, size, px):
    w, h = size
    f, g = font(int(7 * px)), font(int(3.2 * px))
    d.text((4 * px, 3 * px), "GRUNDIG", fill=(20, 20, 20), font=f)
    d.text((4 * px, 13 * px), "Super Color 8236", fill=(20, 20, 20), font=font(int(5 * px)))
    for i, t in enumerate(("220 V~  50 Hz  110 W", "Typ 66 cm   Made in Germany", "Vor dem Öffnen Netzstecker ziehen")):
        d.text((4 * px, (22 + 5.5 * i) * px), t, fill=(30, 30, 30), font=g)
    d.rectangle([0, 0, w - 1, h - 1], outline=(40, 40, 40), width=2)


lx0, lx1, lz0, lz1 = L.LABEL
m = rear & (X > lx0) & (X < lx1) & (Z > lz0) & (Z < lz1)
ld = decal((-lx1, -lx0, lz0, lz1), 8, label, (214, 210, 196))
base[m] = sample(ld, -X, Z, m)
rough[m] = .6

# The lamp's swatch
sw = np.zeros((T, T), bool)
sw[:, :int(.015 * T)] = True
base[sw] = srgb((110, 14, 10))
rough[sw] = .3
ao[sw] = 1

outside = (mid < 0) & ~sw
ao[outside] = 1
base *= (.72 + .28 * ao)[..., None]
n = nmap.copy()
n[outside | sw] = (.5, .5, 1)
os.makedirs(os.path.join(HERE, "textures"), exist_ok=True)


def save(a, name):
    Image.fromarray(np.clip(a * 255 + .5, 0, 255).astype(np.uint8)).save(os.path.join(HERE, "textures", name))


save(base, "tv27_basecolor.png")
save(n, "tv27_normal.png")
save(np.dstack([ao, rough, np.zeros_like(ao)]), "tv27_orm.png")
print("textures written")
