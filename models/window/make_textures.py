#!/usr/bin/env python3
"""Paint what the bakes need (pre), then turn the bakes into the textures (post).
  python3 make_textures.py pre|post <workdir>"""

import math
import os
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import layout as L

STAGE, WORK = sys.argv[1:3]
# How bright the street is: what the lamps light, and what shines by itself.
EXPOSURE, SHINE = 0.4, 0.4


def noise(w, h, cell, seed):
    """Smooth noise in 0..1, by blowing up a small random picture."""
    r = np.random.default_rng(seed).uniform(0, 255, (max(2, h // cell + 2), max(2, w // cell + 2))).astype(np.uint8)
    return np.asarray(Image.fromarray(r).resize((w, h), Image.BICUBIC), np.float32) / 255


def fbm(w, h, cell, seed, octaves=4):
    return sum(noise(w, h, max(1, cell >> i), seed + i) / 2 ** i for i in range(octaves)) / (2 - 2 ** (1 - octaves))


def to_srgb(a):
    a = np.clip(a, 0, 1)
    return np.where(a < .0031308, a * 12.92, 1.055 * a ** (1 / 2.4) - .055)


def save(a, name, size=None):
    im = Image.fromarray((np.clip(a, 0, 1) * 255 + .5).astype(np.uint8))
    if size:
        im = im.resize((size, size), Image.LANCZOS)
    im.save(name, optimize=True)


def curtain_print():
    """White cotton with small shapes in the primary colours, as printed around 1985."""
    w, h = L.PRINT
    S = 2
    im = Image.new("RGB", (w * S, h * S), (232, 228, 214))
    d = ImageDraw.Draw(im)
    rng = np.random.default_rng(4)
    cols = [(204, 44, 40), (32, 66, 158), (238, 186, 36), (26, 146, 136), (28, 28, 34)]
    step = 88
    k = 0
    for j in range(-1, h // step + 2):
        for i in range(-1, w // step + 2):
            x, y = (i + .5 * (j % 2)) * step + rng.uniform(-9, 9), j * step + rng.uniform(-9, 9)
            c = cols[(i * 2 + j * 3 + k) % 4]
            kind = (i + 2 * j) % 5
            a = rng.uniform(0, math.pi)
            P = lambda r, t: ((x + r * math.cos(a + t)) * S, (y + r * math.sin(a + t)) * S)
            if kind == 0:
                d.polygon([P(24, 0), P(24, 2.1), P(24, 4.2)], fill=c)
            elif kind == 1:
                d.ellipse([(x - 17) * S, (y - 17) * S, (x + 17) * S, (y + 17) * S], outline=c, width=7 * S)
            elif kind == 2:
                d.polygon([P(22, .78), P(22, 2.36), P(22, 3.93), P(22, 5.5)], fill=c)
            elif kind == 3:
                pts = [((x - 30 + 12 * q) * S, (y + (9 if q % 2 else -9)) * S) for q in range(6)]
                d.line(pts, fill=cols[4], width=5 * S, joint="curve")
            else:
                for q in range(3):
                    d.line([P(20, 0)[0] + q * 13 * S, P(20, 0)[1], P(20, 3.14)[0] + q * 13 * S, P(20, 3.14)[1]], fill=c, width=5 * S)
            for q in range(2):
                px, py = x + rng.uniform(-40, 40), y + rng.uniform(26, 44) * (1 if q else -1)
                d.ellipse([(px - 3.5) * S, (py - 3.5) * S, (px + 3.5) * S, (py + 3.5) * S], fill=cols[(i + j + q) % 3])
        k += 1
    a = np.asarray(im.resize((w, h), Image.LANCZOS), np.float32) / 255
    a *= (.94 + .09 * fbm(w, h, 3, 1, 2))[..., None]
    save(a, os.path.join(WORK, "curtain_print.png"))


def window_pictures():
    """Eight windows as they look from across a street at night, 4 x 2."""
    C = 256
    sheet = Image.new("RGB", (4 * C, 2 * C))
    rng = np.random.default_rng(8)
    yy, xx = np.mgrid[0:C, 0:C].astype(np.float32) / C

    def grad(top, bottom, glow=None):
        a = np.array(top, np.float32) * (1 - yy[..., None]) + np.array(bottom, np.float32) * yy[..., None]
        if glow:
            (gx, gy, r), col = glow
            a += np.array(col, np.float32) * np.exp(-((xx - gx) ** 2 + (yy - gy) ** 2) / r ** 2)[..., None]
        return Image.fromarray(np.clip(a, 0, 255).astype(np.uint8))

    def folds(d, x0, x1, col, n):
        for i in range(n):
            x = x0 + (x1 - x0) * i / n
            k = .72 + .28 * math.sin(i * 2.3)
            d.rectangle([x, 12, x + (x1 - x0) / n, C - 14], fill=tuple(int(c * k) for c in col))

    def frame(d, col, post=True):
        d.rectangle([0, 0, C - 1, C - 1], outline=col, width=12)
        if post:
            d.rectangle([C // 2 - 6, 0, C // 2 + 6, C], fill=col)

    for i in range(8):
        if i == 0:  # dark
            im = grad((10, 12, 18), (7, 8, 12))
            d = ImageDraw.Draw(im)
            folds(d, 12, 50, (30, 28, 30), 4)
            folds(d, C - 50, C - 12, (30, 28, 30), 4)
            frame(d, (66, 56, 44))
        elif i == 1:  # dark, blind down
            im = grad((34, 30, 28), (28, 25, 24))
            d = ImageDraw.Draw(im)
            for y in range(14, 190, 9):
                d.line([12, y, C - 12, y], fill=(22, 20, 20), width=2)
            d.rectangle([12, 190, C - 12, C - 12], fill=(8, 9, 13))
            frame(d, (66, 56, 44))
        elif i == 2:  # lit, curtains at the sides, a plant
            im = grad((255, 214, 140), (226, 160, 84), ((.5, .12, .35), (60, 50, 30)))
            d = ImageDraw.Draw(im)
            folds(d, 12, 66, (176, 84, 40), 6)
            folds(d, C - 66, C - 12, (176, 84, 40), 6)
            d.rectangle([12, 12, C - 12, 44], fill=(150, 70, 34))
            d.ellipse([150, 170, 200, 232], fill=(30, 40, 20))
            d.polygon([(175, 180), (160, 140), (172, 176), (180, 130), (183, 176), (198, 146)], fill=(30, 40, 20))
            d.rectangle([160, 222, 190, 246], fill=(60, 30, 16))
            frame(d, (74, 54, 36))
        elif i == 3:  # kitchen: a lamp, a short lace curtain
            im = grad((236, 216, 170), (214, 186, 130), ((.5, .34, .2), (90, 80, 60)))
            d = ImageDraw.Draw(im)
            d.line([C // 2 + 30, 12, C // 2 + 30, 60], fill=(40, 30, 20), width=3)
            d.pieslice([C // 2 - 6, 50, C // 2 + 66, 130], 180, 360, fill=(150, 40, 30))
            d.ellipse([C // 2 + 14, 84, C // 2 + 46, 104], fill=(255, 250, 220))
            for x in range(12, C - 12, 8):
                d.rectangle([x, 150, x + 4, C - 12], fill=(250, 236, 200))
            d.rectangle([12, 146, C - 12, 152], fill=(170, 140, 100))
            frame(d, (78, 60, 42))
        elif i == 4:  # lit behind drawn curtains
            im = grad((150, 86, 34), (120, 62, 24))
            d = ImageDraw.Draw(im)
            folds(d, 12, C - 12, (176, 100, 40), 17)
            frame(d, (62, 46, 32))
        elif i == 5:  # a television
            im = grad((12, 16, 30), (16, 24, 48), ((.3, .75, .42), (58, 96, 190)))
            d = ImageDraw.Draw(im)
            folds(d, 12, 52, (26, 34, 62), 4)
            folds(d, C - 52, C - 12, (26, 34, 62), 4)
            frame(d, (52, 52, 58))
        elif i == 6:  # stairwell
            im = grad((176, 190, 150), (150, 164, 128), ((.5, .1, .3), (50, 50, 40)))
            d = ImageDraw.Draw(im)
            d.line([0, 200, C, 120], fill=(50, 52, 44), width=7)
            for x in range(20, C, 30):
                d.line([x, 198 - x * 80 // C, x, C], fill=(60, 62, 52), width=3)
            frame(d, (64, 60, 48))
        else:  # entrance door
            im = grad((30, 26, 22), (24, 20, 18))
            d = ImageDraw.Draw(im)
            d.rectangle([150, 30, 216, 150], fill=(120, 128, 100))
            d.rectangle([40, 30, 110, 150], fill=(96, 104, 82))
            frame(d, (58, 50, 40), post=False)
            d.rectangle([124, 0, 132, C], fill=(58, 50, 40))
        a = np.asarray(im, np.float32) * (.9 + .2 * noise(C, C, 24, 30 + i))[..., None]
        sheet.paste(Image.fromarray(np.clip(a, 0, 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(.8)), (i % 4 * C, i // 4 * C))
    sheet.save(os.path.join(WORK, "windows_sheet.png"))


def sky():
    """The far distance. Columns are azimuth; the lower half is -4..14 degrees up, the upper half 14..90."""
    W, H = 2048, 512
    rng = np.random.default_rng(12)
    row = np.arange(H)[:, None] + .5
    el = np.where(row > H / 2, 14 - (row - H / 2) / (H / 2) * 18, 14 + (H / 2 - row) / (H / 2) * 76) + np.zeros((1, W))
    az = np.linspace(0, 1, W)[None, :] + np.zeros((H, 1))
    glow = np.exp(-np.clip(el, 0, None) / 5.5) * (.75 + .5 * np.exp(-((az - .62) / .22) ** 2))
    cloud = fbm(W, H, 160, 3)
    night = np.array([11, 15, 29], np.float32) * (.55 + .45 * np.exp(-np.clip(el, 0, None) / 40))[..., None]
    a = night + glow[..., None] * np.array([64, 34, 13], np.float32) * (.75 + .5 * cloud)[..., None]
    a += (np.clip(cloud - .5, 0, 1) * np.exp(-np.clip(el, 0, None) / 25))[..., None] * np.array([26, 15, 8], np.float32)
    # the ragged tops of spruce and roofs, and the ground under them
    x = np.arange(W)
    top = 1.1 + 2.2 * fbm(W, 1, 70, 5)[0] + .9 * np.abs(np.sin(x * .9) * noise(W, 1, 3, 6)[0])
    roofs = np.zeros(W)
    for _ in range(26):
        c, wd, hh = rng.uniform(0, W), rng.uniform(18, 60), rng.uniform(.8, 2.6)
        roofs = np.maximum(roofs, np.clip(1 - np.abs(x - c) / wd, 0, 1) ** .4 * hh)
    top = np.maximum(top, roofs)
    dark = np.clip((top[None, :] - el) * 6, 0, 1)
    a = a * (1 - dark[..., None]) + dark[..., None] * np.array([5, 6, 6], np.float32)
    for _ in range(25):
        c, e = rng.integers(4, W - 4), rng.uniform(-.6, 1.6)
        r = int(H / 2 + (14 - e) / 18 * H / 2)
        col = np.array(((255, 170, 70), (255, 170, 70), (255, 214, 150), (200, 220, 255))[rng.integers(0, 4)], np.float32) * rng.uniform(.4, 1)
        a[r - 1:r + 1, c - 1:c + 1] = col
        a[r - 3:r + 3, c - 3:c + 3] += col * .12
    Image.fromarray(np.clip(a, 0, 255).astype(np.uint8)).save(os.path.join(WORK, "sky.png"))


def pre():
    curtain_print()
    window_pictures()
    sky()


def post():
    out = os.path.join(HERE, "textures")
    os.makedirs(out, exist_ok=True)
    ld = lambda n: np.load(os.path.join(WORK, n + ".npy"))
    S = L.SIZE
    if os.path.exists(os.path.join(WORK, "in_ao.npy")):
        col, ao, rough, metal, nrm = ld("in_color"), ld("in_ao")[..., 0], ld("in_rough")[..., 0], ld("in_metal")[..., 0], ld("in_normal")
        used = col.sum(-1) > 0
        ao = np.where(used, ao, 1)
        grain = .975 + .05 * fbm(S, S, 6, 2, 3)
        save(to_srgb(col * (1 - .5 * (1 - ao) ** 1.2)[..., None] * grain[..., None]), os.path.join(out, "window_basecolor.png"))
        save(np.stack([ao, np.where(used, rough, 1), metal], -1), os.path.join(out, "window_orm.png"))
        flat = nrm.sum(-1) < .01
        nrm[flat] = (.5, .5, 1)
        save(nrm, os.path.join(out, "window_normal.png"))
    if os.path.exists(os.path.join(WORK, "st_lit.npy")):
        lit, emit = ld("st_lit"), ld("st_emit")
        refl, emit = np.clip(lit - emit, 0, None), emit * SHINE
        lin = 1 - np.exp(-refl * EXPOSURE)
        save(to_srgb(lin + emit), os.path.join(out, "street_basecolor.png"))
        save(to_srgb(emit), os.path.join(out, "street_emissive.png"), 512)


{"pre": pre, "post": post}[STAGE]()
