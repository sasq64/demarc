#!/usr/bin/env python3
"""Paint the hall's textures into textures/: python3 make_textures.py. Needs numpy and Pillow.
Tiling ones for the floor, the brick and the roof, an atlas for everything else that is lit (`swatches.GEAR`),
and one for what glows (`swatches.GLOW`): the pictures on the small screens, signs and lamps."""

import math
import os
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import swatches as S

OUT = os.path.join(HERE, "textures")
CELL = 256
rng = np.random.default_rng(1991)


def font(size, mono=False, bold=True):
    names = (("LiberationMono-Bold.ttf", "DejaVuSansMono-Bold.ttf") if mono else
             ("LiberationSans-Bold.ttf", "DejaVuSans-Bold.ttf") if bold else ("LiberationSans-Regular.ttf", "DejaVuSans.ttf"))
    for name in names:
        for folder in ("/usr/share/fonts/liberation", "/usr/share/fonts/TTF", "/usr/share/fonts/truetype/liberation",
                       "/usr/share/fonts/truetype/dejavu"):
            if os.path.exists(os.path.join(folder, name)):
                return ImageFont.truetype(os.path.join(folder, name), size)
    return ImageFont.load_default(size)


def noise(size, cells, octaves=4, seed=0):
    """Value noise that tiles, 0 to 1."""
    r = np.random.default_rng(seed)
    out, amp, total = np.zeros((size, size)), 1.0, 0.0
    for _ in range(octaves):
        n = min(cells, size)
        g = r.random((n, n))
        idx = np.arange(size) * n / size
        i0 = idx.astype(int)
        f = idx - i0
        f = f * f * (3 - 2 * f)
        i1 = (i0 + 1) % n
        rows = g[i0] * (1 - f)[:, None] + g[i1] * f[:, None]
        out += amp * (rows[:, i0] * (1 - f) + rows[:, i1] * f)
        total += amp
        amp, cells = amp / 2, cells * 2
    return out / total


def normal_map(height, strength):
    dx = (np.roll(height, -1, 1) - np.roll(height, 1, 1)) * strength
    dy = (np.roll(height, -1, 0) - np.roll(height, 1, 0)) * strength
    n = np.dstack([-dx, dy, np.ones_like(height)])
    n /= np.linalg.norm(n, axis=2, keepdims=True)
    return n * 0.5 + 0.5


def save(name, a):
    a = np.clip(a, 0, 1)
    Image.fromarray(np.round(a * 255).astype(np.uint8)).save(os.path.join(OUT, name + ".png"))


def orm(shape, occlusion=1.0, rough=0.7, metal=0.0):
    return np.dstack([np.broadcast_to(v, shape) for v in (occlusion, rough, metal)])


# ---------------------------------------------------------------- tiling

def floor(size=2048):
    """Sealed concrete, 4 m across, with a joint every 2 m."""
    big, fine = noise(size, 4, 5, 1), noise(size, 64, 3, 2)
    stain = np.clip((noise(size, 6, 4, 3) - 0.55) * 4, 0, 1)
    v = 0.30 + 0.07 * (big - 0.5) + 0.04 * (fine - 0.5) - 0.07 * stain
    y, x = np.mgrid[0:size, 0:size]
    joint = np.minimum(np.abs((x + 6) % (size // 2) - 6), np.abs((y + 6) % (size // 2) - 6))
    joint = np.clip(1 - joint / 3.0, 0, 1)
    v = v * (1 - 0.45 * joint)
    color = np.dstack([v * 1.0, v * 0.985, v * 0.96])
    save("party_floor_basecolor", color)
    save("party_floor_normal", normal_map(fine * 0.3 - joint * 0.8 + big * 0.5, 2.0))
    save("party_floor_orm", orm(v.shape, 1 - 0.3 * joint, np.clip(0.42 + 0.3 * (fine - 0.5) + 0.25 * stain, 0, 1)))


def brick(size=2048):
    """Running bond, 2.4 m across: ten bricks a row, thirty rows."""
    rows, cols = 30, 10
    h, w = size / rows, size / cols
    y, x = np.mgrid[0:size, 0:size]
    row = (y / h).astype(int)
    xs = (x + (row % 2) * w / 2) % size
    col = (xs / w).astype(int)
    edge = np.minimum(np.minimum(xs % w, w - xs % w) / 5.0, np.minimum(y % h, h - y % h) / 5.0)
    face = np.clip(edge, 0, 1)
    r = np.random.default_rng(7)
    tone = r.random((rows, cols))[row, col]
    soot = r.random((rows, cols))[row, col] < 0.12
    grain = noise(size, 96, 3, 8)
    base = np.array([0.50, 0.24, 0.17])[None, None] + (tone[..., None] - 0.5) * np.array([0.16, 0.10, 0.07])
    base = np.where(soot[..., None], base * 0.55, base) * (0.85 + 0.3 * grain[..., None])
    mortar = np.array([0.40, 0.38, 0.35]) * (0.8 + 0.4 * noise(size, 128, 2, 9)[..., None])
    dirt = 0.75 + 0.25 * noise(size, 3, 4, 10)[..., None]
    save("party_brick_basecolor", (base * face[..., None] + mortar * (1 - face[..., None])) * dirt)
    save("party_brick_normal", normal_map(face * 1.0 + grain * 0.25, 2.5))
    save("party_brick_orm", orm(face.shape, 0.6 + 0.4 * face, 0.88))


def roof(size=1024):
    """Corrugated sheet seen from below, 1 m across, the ribs running along v."""
    y, x = np.mgrid[0:size, 0:size]
    phase = (x / size * 5) % 1.0
    rib = np.clip(np.minimum(phase, 1 - phase) * 6 - 0.6, 0, 1)
    rust = np.clip((noise(size, 5, 4, 20) - 0.6) * 5, 0, 1)[..., None]
    v = (0.20 + 0.05 * rib + 0.03 * (noise(size, 48, 3, 21) - 0.5))[..., None]
    color = v * np.array([0.95, 1.0, 1.02]) * (1 - rust) + rust * np.array([0.22, 0.12, 0.07])
    save("party_roof_basecolor", color)
    save("party_roof_normal", normal_map(rib, 6.0))
    save("party_roof_orm", orm(rib.shape, 0.75 + 0.25 * rib, 0.62))


# ---------------------------------------------------------------- the atlas of what is lit

class Atlas:
    def __init__(self, size=2048):
        self.size = size
        self.color = np.zeros((size, size, 3))
        self.height = np.zeros((size, size))
        self.rough = np.full((size, size), 0.7)
        self.metal = np.zeros((size, size))

    def box(self, name):
        c, r, w, h = S.GEAR[name]
        k = self.size // 8
        return slice(r * k, (r + h) * k), slice(c * k, (c + w) * k)

    def plain(self, name, color, amp=0.06, rough=0.7, metal=0.0, cells=24, seed=0):
        ys, xs = self.box(name)
        n = noise(self.size, cells, 3, seed + 100)[ys, xs]
        self.color[ys, xs] = np.array(color)[None, None] * (1 + amp * (n[..., None] - 0.5) * 2)
        self.rough[ys, xs], self.metal[ys, xs] = rough, metal
        self.height[ys, xs] = n * 0.05

    def paste(self, name, img, rough=0.7, metal=0.0, height=None):
        ys, xs = self.box(name)
        w, h = xs.stop - xs.start, ys.stop - ys.start
        a = np.asarray(img.convert("RGB").resize((w, h), Image.LANCZOS)) / 255
        self.color[ys, xs] = a
        self.rough[ys, xs], self.metal[ys, xs] = rough, metal
        self.height[ys, xs] = a.mean(2) * 0.3 if height is None else height


def canvas(cells_w, cells_h, color, k=256):
    img = Image.new("RGB", (cells_w * k, cells_h * k), color)
    return img, ImageDraw.Draw(img)


def centred(d, box, text, f, fill):
    l, t, r, b = d.textbbox((0, 0), text, font=f)
    d.text(((box[0] + box[2] - r - l) / 2, (box[1] + box[3] - b - t) / 2), text, font=f, fill=fill)


def wood(at, name, light, dark, seed):
    ys, xs = at.box(name)
    h, w = ys.stop - ys.start, xs.stop - xs.start
    y, x = np.mgrid[0:h, 0:w]
    warp = noise(at.size, 6, 3, seed)[ys, xs]
    grain = 0.5 + 0.5 * np.sin((y / h * 26 + warp * 9) * 2 * math.pi + x / w * 3)
    fine = noise(at.size, 128, 2, seed + 1)[ys, xs]
    t = (0.65 * grain + 0.35 * fine)[..., None]
    at.color[ys, xs] = np.array(dark) * (1 - t) + np.array(light) * t
    at.rough[ys, xs] = 0.5
    at.height[ys, xs] = grain * 0.03


def keys(color, key, legend):
    """A keyboard from above, twice as wide as a cell."""
    img, d = canvas(2, 1, color)
    for row in range(6):
        y = 22 + row * 37
        x = 14
        while x < 380:
            w = 26 if not (row == 5 and 110 < x < 130) else 150
            if row in (2, 3, 4) and x == 14:
                w = 26 + row * 8
            d.rounded_rectangle((x, y, x + w - 3, y + 31), 3, fill=key, outline=tuple(int(v * 0.7) for v in key))
            d.rectangle((x + 4, y + 4, x + 9, y + 9), fill=legend)
            x += w + 2
        for x in (398, 426, 454, 482):  # the pad on the right
            d.rounded_rectangle((x, y, x + 23, y + 31), 3, fill=key, outline=tuple(int(v * 0.7) for v in key))
    return img


def tower(color, dark, glass=False):
    """A PC's front."""
    img, d = canvas(1, 1, color)
    if glass:
        d.rectangle((0, 0, 255, 255), fill=(10, 10, 12))
        d.rectangle((14, 14, 241, 241), outline=(40, 40, 46), width=3)
        for y in (70, 150, 220):
            d.ellipse((60, y - 34, 196, y + 34) if y < 200 else (90, 200, 166, 250), outline=(28, 30, 36), width=6)
        return img
    for i in range(3):
        y = 18 + i * 34
        d.rectangle((24, y, 231, y + 28), fill=dark, outline=tuple(int(v * 0.6) for v in dark))
        d.rectangle((60, y + 11, 196, y + 15), fill=tuple(int(v * 0.55) for v in dark))
    d.rectangle((60, 126, 196, 144), fill=dark, outline=tuple(int(v * 0.6) for v in dark))
    d.rectangle((70, 133, 150, 136), fill=(20, 20, 20))
    d.ellipse((112, 168, 144, 200), fill=tuple(int(v * 0.8) for v in color), outline=dark, width=2)
    for y in range(214, 250, 6):
        d.line((40, y, 216, y), fill=tuple(int(v * 0.7) for v in color), width=2)
    return img


def banner(kind):
    if kind == "round":
        img, d = canvas(2, 2, (8, 10, 30))
        d.ellipse((36, 36, 476, 476), fill=(14, 30, 110), outline=(60, 110, 255), width=10)
        for i in range(12):
            a = i * math.pi / 6
            d.polygon([(256 + 232 * math.cos(a + s), 256 + 232 * math.sin(a + s)) for s in (-0.11, 0.11)] +
                      [(256 + 190 * math.cos(a + s), 256 + 190 * math.sin(a + s)) for s in (0.11, -0.11)], fill=(60, 110, 255))
        d.ellipse((120, 120, 392, 392), fill=(8, 10, 30), outline=(60, 110, 255), width=8)
        centred(d, (120, 110, 392, 392), "64", font(170), (120, 170, 255))
        return img
    if kind == "wide":
        img, d = canvas(3, 1, (235, 235, 230))
        d.rectangle((0, 0, 767, 255), outline=(200, 30, 30), width=10)
        d.ellipse((34, 58, 174, 198), fill=(200, 30, 30))
        d.ellipse((74, 98, 134, 158), fill=(235, 235, 230))
        centred(d, (190, 30, 750, 150), "Tastatur & Joystick", font(58), (20, 20, 20))
        centred(d, (190, 150, 750, 230), "8-BIT SUPPLIES SINCE 1985", font(30, bold=False), (90, 90, 90))
        return img
    if kind == "orga":
        img, d = canvas(3, 1, (12, 12, 14))
        centred(d, (0, 0, 768, 256), "ORGA · COMPO DESK", font(60), (240, 190, 40))
        return img
    if kind == "compo":
        img, d = canvas(2, 2, (16, 8, 30))
        for i in range(24):
            c = (255 - i * 8, 40 + i * 4, 120 + i * 5)
            d.rectangle((0, 300 + i * 9, 512, 309 + i * 9), fill=tuple(int(v * 0.5) for v in c))
        centred(d, (0, 40, 512, 170), "DEMARC", font(110), (255, 220, 60))
        centred(d, (0, 170, 512, 250), "PARTY 2026", font(64), (120, 220, 255))
        centred(d, (0, 250, 512, 300), "easter weekend · bring your breadbin", font(22, bold=False), (220, 220, 220))
        return img
    img, d = canvas(1, 2, (20, 60, 70) if kind == "tall_a" else (70, 16, 30))
    word, c = ("OLDSKOOL", (120, 255, 230)) if kind == "tall_a" else ("PIXELS", (255, 200, 90))
    f = font(60)
    for i, ch in enumerate(word):
        centred(d, (0, 20 + i * 58, 256, 80 + i * 58), ch, f, c)
    return img


def gear():
    at = Atlas()
    at.plain("table_white", (0.78, 0.77, 0.74), 0.04, 0.45, seed=1)
    at.plain("table_grey", (0.50, 0.50, 0.50), 0.05, 0.5, seed=2)
    wood(at, "table_wood", (0.62, 0.42, 0.24), (0.42, 0.26, 0.13), 3)
    wood(at, "table_birch", (0.80, 0.68, 0.48), (0.66, 0.52, 0.33), 4)
    at.plain("chair_black", (0.07, 0.07, 0.075), 0.2, 0.55, seed=5, cells=96)
    at.plain("chair_blue", (0.08, 0.16, 0.42), 0.25, 0.9, seed=6, cells=128)
    at.plain("chair_red", (0.45, 0.07, 0.06), 0.25, 0.9, seed=7, cells=128)
    at.plain("chair_legs", (0.55, 0.56, 0.58), 0.1, 0.35, 1.0, seed=8)
    at.plain("case_beige", (0.74, 0.69, 0.56), 0.05, 0.6, seed=9)
    at.plain("case_black", (0.05, 0.05, 0.055), 0.2, 0.5, seed=10)
    at.plain("case_grey", (0.42, 0.43, 0.45), 0.06, 0.5, seed=11)
    at.plain("case_white", (0.82, 0.82, 0.80), 0.04, 0.5, seed=12)
    at.paste("tower_beige", tower((188, 176, 142), (160, 150, 120)), 0.6)
    at.paste("tower_black", tower((16, 16, 18), (34, 34, 38)), 0.5)
    at.paste("tower_grey", tower((120, 122, 126), (60, 62, 66)), 0.5)
    at.paste("tower_glass", tower(None, None, True), 0.15)
    at.paste("keys_beige", keys((170, 160, 130), (214, 206, 180), (90, 86, 74)), 0.6)
    at.paste("keys_black", keys((14, 14, 16), (34, 34, 38), (150, 150, 150)), 0.5)
    at.paste("deck_black", keys((18, 18, 20), (30, 30, 34), (120, 120, 120)).crop((0, 0, 400, 256)), 0.5)
    at.paste("deck_silver", keys((150, 152, 156), (26, 26, 28), (200, 200, 200)).crop((0, 0, 400, 256)), 0.4)
    img, d = canvas(1, 1, (176, 166, 134))
    for y in range(40, 216, 12):
        d.rectangle((40, y, 216, y + 5), fill=(70, 66, 54))
    at.paste("crt_back", img, 0.6)
    at.plain("bezel_black", (0.03, 0.03, 0.032), 0.2, 0.4, seed=13)
    at.plain("steel", (0.13, 0.15, 0.15), 0.25, 0.55, 0.0, cells=12, seed=14)
    at.plain("alu", (0.62, 0.63, 0.65), 0.08, 0.35, 1.0, seed=15)
    wood(at, "plywood", (0.50, 0.38, 0.22), (0.36, 0.26, 0.14), 16)
    at.plain("molton", (0.012, 0.012, 0.014), 0.5, 0.97, cells=200, seed=17)
    img, d = canvas(1, 1, (20, 20, 20))
    for i in range(-256, 512, 64):
        d.polygon(((i, 0), (i + 32, 0), (i + 288, 256), (i + 256, 256)), fill=(220, 180, 20))
    at.paste("ramp", img, 0.7)
    ys, xs = at.box("grille")
    y, x = np.mgrid[0:256, 0:512]
    hole = ((x + (y // 8 % 2) * 4) % 8 < 5) & (y % 8 < 5)
    at.color[ys, xs] = np.where(hole[..., None], 0.006, 0.05)
    at.rough[ys, xs], at.height[ys, xs] = 0.5, np.where(hole, 0.0, 0.3)
    img, d = canvas(2, 1, (14, 14, 16))
    d.rectangle((0, 0, 511, 255), outline=(170, 172, 176), width=12)
    for cx in (256,):
        d.rectangle((cx - 6, 0, cx + 6, 255), fill=(170, 172, 176))
    for cx, cy in ((0, 0), (511, 0), (0, 255), (511, 255)):
        d.ellipse((cx - 30, cy - 30, cx + 30, cy + 30), fill=(190, 192, 196))
    for cx in (128, 384):
        d.rectangle((cx - 26, 104, cx + 26, 152), fill=(60, 60, 64), outline=(170, 172, 176), width=4)
    at.paste("flightcase", img, 0.5)
    img, d = canvas(2, 1, (26, 27, 30))
    for i in range(24):
        x = 18 + i * 20
        d.rectangle((x + 6, 110, x + 8, 236), fill=(6, 6, 6))
        y = 120 + int(rng.random() * 100)
        d.rectangle((x + 1, y, x + 13, y + 12), fill=(200, 200, 200) if i % 8 else (220, 60, 50))
        for k in range(4):
            d.ellipse((x + 2, 14 + k * 22, x + 12, 24 + k * 22), fill=((70, 130, 220), (220, 200, 60), (90, 200, 110), (210, 80, 80))[k])
    at.paste("mixer", img, 0.5)
    img, d = canvas(1, 2, (44, 52, 50))
    d.rectangle((6, 6, 249, 505), outline=(20, 24, 24), width=6)
    d.rectangle((126, 6, 130, 505), fill=(20, 24, 24))
    for x in (100, 148):
        d.rectangle((x, 250, x + 8, 300), fill=(150, 150, 150))
    at.paste("door", img, 0.5)
    img, d = canvas(1, 2, (5, 7, 12))
    for i in range(5):
        d.rectangle((i * 62 + 2, 0, i * 62 + 8, 511), fill=(30, 34, 34))
    for j in range(9):
        d.rectangle((0, j * 63, 255, j * 63 + 6), fill=(30, 34, 34))
    at.paste("window", img, 0.2)
    for kind in ("wide", "orga", "round", "tall_a", "tall_b", "compo"):
        at.paste("banner_" + kind, banner(kind), 0.85)
    at.paste("c64", keys((150, 132, 104), (62, 54, 46), (190, 180, 160)), 0.6)
    at.plain("lamp", (0.02, 0.02, 0.022), 0.3, 0.35, seed=18)
    img, d = canvas(1, 1, (190, 30, 30))
    d.rectangle((0, 96, 255, 160), fill=(235, 235, 235))
    at.paste("can", img, 0.3, 1.0)
    save("party_gear_basecolor", at.color)
    save("party_gear_normal", normal_map(at.height, 3.0))
    save("party_gear_orm", np.dstack([np.ones_like(at.rough), at.rough, at.metal]))


# ---------------------------------------------------------------- the atlas of what glows

def words(d, box, r, colors, line=7, gap=3, indent=True):
    """Lines of something like text."""
    x0, y0, x1, y1 = box
    y, depth = y0, 0
    while y + line - gap <= y1:
        if r.random() < 0.12:
            y += line
            continue
        depth = int(np.clip(depth + r.integers(-1, 2), 0, 4)) if indent else 0
        x = x0 + depth * 10
        end = x0 + (x1 - x0) * (0.3 + 0.7 * r.random())
        while x < end:
            w = int(r.integers(6, 34))
            d.rectangle((x, y, min(x + w, x1), y + line - gap), fill=colors[int(r.integers(len(colors)))])
            x += w + 4
        y += line


def code(r, theme):
    bg, bar, cols = theme
    img, d = canvas(1, 1, bg)
    d.rectangle((0, 0, 255, 12), fill=bar)
    d.rectangle((0, 13, 44, 255), fill=tuple(int(v * 0.8) for v in bg))
    words(d, (4, 18, 40, 250), r, [tuple(int(v * 0.5 + 60) for v in bg)], indent=False)
    words(d, (52, 18, 250, 236), r, cols)
    d.rectangle((0, 244, 255, 255), fill=bar)
    return img


def tracker(r, bg, fg, hi):
    img, d = canvas(1, 1, bg)
    d.rectangle((0, 0, 255, 70), fill=tuple(min(255, v + 30) for v in bg))
    for i in range(4):
        d.rectangle((8 + i * 62, 8, 62 + i * 62, 30), outline=fg)
        pts = [(10 + i * 62 + k * 5, 50 + int(14 * math.sin(k * (0.6 + i * 0.3) + r.random()))) for k in range(10)]
        d.line(pts, fill=hi, width=2)
    d.rectangle((0, 150, 255, 160), fill=tuple(min(255, v + 70) for v in bg))
    for row in range(22):
        y = 76 + row * 8
        for ch in range(4):
            if r.random() < 0.55:
                x = 26 + ch * 58
                d.rectangle((x, y, x + 16, y + 4), fill=fg)
                d.rectangle((x + 20, y, x + 30, y + 4), fill=hi)
                if r.random() < 0.4:
                    d.rectangle((x + 34, y, x + 48, y + 4), fill=fg)
        d.rectangle((4, y, 16, y + 4), fill=tuple(int(v * 0.6) for v in fg))
    return img


def c64(r, lines):
    img, d = canvas(1, 1, (108, 94, 181))
    d.rectangle((28, 34, 227, 221), fill=(53, 40, 121))
    f = font(9, mono=True)
    for i, t in enumerate(lines):
        d.text((32, 40 + i * 10, ), t, font=f, fill=(108, 94, 181))
    return img


def workbench(r):
    img, d = canvas(1, 1, (0, 85, 170))
    d.rectangle((0, 0, 255, 12), fill=(255, 255, 255))
    d.text((4, 0), "Workbench Screen", font=font(10), fill=(0, 0, 34))
    for _ in range(3):
        x, y = int(r.integers(8, 120)), int(r.integers(22, 130))
        w, h = int(r.integers(90, 130)), int(r.integers(60, 110))
        d.rectangle((x, y, x + w, y + h), fill=(0, 85, 170), outline=(255, 255, 255), width=2)
        d.rectangle((x, y, x + w, y + 10), fill=(255, 255, 255))
        for k in range(int(r.integers(2, 6))):
            ix, iy = x + 12 + (k % 3) * 36, y + 22 + (k // 3) * 36
            d.rectangle((ix, iy, ix + 20, iy + 16), fill=(255, 136, 0), outline=(0, 0, 34))
            d.rectangle((ix - 2, iy + 20, ix + 22, iy + 23), fill=(255, 255, 255))
    return img


def commander(r):
    img, d = canvas(1, 1, (0, 0, 168))
    for x in (2, 130):
        d.rectangle((x, 4, x + 123, 232), outline=(84, 255, 255), width=1)
        words(d, (x + 6, 12, x + 118, 226), r, [(84, 255, 255), (255, 255, 255), (255, 255, 84)], indent=False)
    d.rectangle((2, 60, 125, 67), fill=(0, 168, 168))
    d.rectangle((0, 244, 255, 255), fill=(0, 168, 168))
    return img


def effect(kind, r):
    y, x = np.mgrid[0:CELL, 0:CELL] / CELL
    if kind == "plasma":
        a, b, c = r.random(3) * 6
        v = np.sin(x * 9 + a) + np.sin(y * 7 + b) + np.sin((x + y) * 8 + c) + np.sin(np.hypot(x - 0.5, y - 0.4) * 14)
        rgb = np.dstack([0.5 + 0.5 * np.sin(v * 1.6 + k) for k in r.random(3) * 6])
    elif kind == "tunnel":
        dx, dy = x - 0.5, y - 0.5
        rad, ang = np.hypot(dx, dy) + 1e-3, np.arctan2(dy, dx)
        t = ((0.25 / rad * 4).astype(int) + (ang / math.pi * 8).astype(int)) % 2
        rgb = np.dstack([t * 0.9, t * 0.5 + 0.1, 1 - t * 0.7]) * np.clip(rad * 3.2, 0, 1)[..., None]
    elif kind == "fire":
        n = noise(CELL, 8, 4, int(r.integers(999)))
        v = np.clip(n * 1.6 * y ** 1.5 * 1.9, 0, 1)
        rgb = np.dstack([np.clip(v * 3, 0, 1), np.clip(v * 3 - 1, 0, 1), np.clip(v * 3 - 2, 0, 1)])
    elif kind == "bars":
        rgb = np.zeros((CELL, CELL, 3)) + np.array([0.0, 0.0, 0.1])
        for i in range(9):
            c = 0.5 + 0.5 * np.sin(np.array([0, 2, 4]) + i * 0.7)
            w = np.clip(1 - np.abs(y - (0.15 + i * 0.085 + 0.03 * np.sin(i))) / 0.035, 0, 1)
            rgb = np.maximum(rgb, w[..., None] * c)
    elif kind == "mandel":
        cplx = (x * 3 - 2.2) + 1j * (y * 2.4 - 1.2)
        z, n = np.zeros_like(cplx), np.zeros(cplx.shape)
        for _ in range(40):
            z = np.where(np.abs(z) < 4, z * z + cplx, z)
            n += np.abs(z) < 4
        rgb = np.dstack([0.5 + 0.5 * np.sin(n * 0.3 + k) for k in (0, 1.5, 3)]) * (n < 40)[..., None]
    elif kind == "floor":
        sky = np.dstack([0.9 - y * 0.6, 0.2 + y * 0.5, 0.5 + y * 0.3])
        d = 0.12 / np.maximum(y - 0.55, 1e-3)
        chk = (((x - 0.5) * d * 8).astype(int) + (d * 8).astype(int)) % 2
        ground = np.dstack([chk * 0.9, chk * 0.2, chk * 0.9 + 0.1]) * np.clip((y - 0.55) * 5, 0, 1)[..., None]
        rgb = np.where((y > 0.55)[..., None], ground, sky)
        sun = np.hypot(x - 0.5, y - 0.42) < 0.16
        rgb = np.where((sun & (y < 0.55) & ((y * 40).astype(int) % 3 > 0))[..., None], np.array([1.0, 0.85, 0.2]), rgb)
    elif kind == "blobs":
        v = sum(0.012 / ((x - cx) ** 2 + (y - cy) ** 2 + 0.002) for cx, cy in r.random((6, 2)) * 0.7 + 0.15)
        rgb = np.dstack([np.clip(v - 0.9, 0, 1), np.clip(v * 0.6 - 0.3, 0, 1), np.clip(v * 0.25, 0, 1)])
    else:  # stars and a wire cube
        img, d = canvas(1, 1, (0, 0, 8))
        for _ in range(140):
            px, py, b = int(r.integers(256)), int(r.integers(256)), int(r.integers(80, 256))
            d.point((px, py), fill=(b, b, b))
        pts = np.array([[sx, sy, sz] for sx in (-1, 1) for sy in (-1, 1) for sz in (-1, 1)], float)
        a, b = 0.6, 0.4
        rot = np.array([[math.cos(a), 0, math.sin(a)], [0, 1, 0], [-math.sin(a), 0, math.cos(a)]]) @ \
            np.array([[1, 0, 0], [0, math.cos(b), -math.sin(b)], [0, math.sin(b), math.cos(b)]])
        p = pts @ rot.T
        q = [(128 + 150 * v[0] / (v[2] + 3.5), 128 + 150 * v[1] / (v[2] + 3.5)) for v in p]
        for i in range(8):
            for j in range(i + 1, 8):
                if np.sum(np.abs(pts[i] - pts[j])) == 2:
                    d.line((q[i], q[j]), fill=(90, 255, 120), width=2)
        return img
    return Image.fromarray(np.round(np.clip(rgb, 0, 1) * 255).astype(np.uint8))


def browser(r, dark=False):
    bg, ink = ((250, 250, 250), [(60, 60, 60), (120, 120, 120)]) if not dark else ((24, 26, 30), [(200, 200, 200), (120, 130, 150)])
    img, d = canvas(1, 1, bg)
    d.rectangle((0, 0, 255, 22), fill=(222, 225, 230) if not dark else (44, 46, 52))
    d.rounded_rectangle((40, 5, 215, 17), 6, fill=(255, 255, 255) if not dark else (20, 20, 24))
    x, y = int(r.integers(14, 40)), 34
    d.rectangle((x, y, x + 120, y + 60), fill=tuple(int(v) for v in r.integers(60, 230, 3)))
    words(d, (x + 128, y, 244, y + 60), r, ink, indent=False)
    words(d, (x, 104, 244, 246), r, ink + [(40, 100, 220)], line=8, indent=False)
    return img


def desktop(r):
    y, x = np.mgrid[0:CELL, 0:CELL] / CELL
    a, b = r.random(3), r.random(3)
    img = Image.fromarray(np.round(255 * (a * (1 - y[..., None]) + b * y[..., None]) * (0.6 + 0.4 * x[..., None])).astype(np.uint8))
    d = ImageDraw.Draw(img)
    d.rectangle((0, 240, 255, 255), fill=(22, 24, 30))
    for i in range(6):
        d.rectangle((6 + i * 18, 243, 18 + i * 18, 252), fill=tuple(int(v) for v in r.integers(80, 255, 3)))
    for _ in range(int(r.integers(1, 3))):
        px, py, w, h = int(r.integers(10, 90)), int(r.integers(10, 90)), int(r.integers(110, 150)), int(r.integers(80, 130))
        d.rectangle((px, py, px + w, py + h), fill=(28, 30, 36))
        d.rectangle((px, py, px + w, py + 10), fill=(60, 64, 74))
        words(d, (px + 6, py + 16, px + w - 6, py + h - 6), r, [(190, 200, 210), (110, 220, 140)])
    return img


def daw(r):
    img, d = canvas(1, 1, (30, 32, 36))
    d.rectangle((0, 0, 255, 16), fill=(52, 55, 62))
    for t in range(9):
        y = 22 + t * 20
        d.rectangle((0, y, 40, y + 17), fill=(44, 46, 52))
        c = tuple(int(v) for v in r.integers(70, 240, 3))
        x = 44
        while x < 250:
            w = int(r.integers(12, 60))
            if r.random() < 0.7:
                d.rectangle((x, y, min(x + w, 254), y + 17), fill=c)
                d.line([(x + k, y + 9 + int(6 * math.sin(k * 1.3 + t) * r.random())) for k in range(0, min(w, 254 - x), 2)],
                       fill=tuple(v // 3 for v in c))
            x += w + 2
    d.rectangle((0, 204, 255, 255), fill=(22, 23, 26))
    for i in range(20):
        h = int(r.integers(6, 44))
        d.rectangle((6 + i * 12, 250 - h, 14 + i * 12, 250), fill=(80, 220, 120) if h < 34 else (240, 90, 60))
    x = int(r.integers(60, 220))
    d.line((x, 16, x, 204), fill=(255, 255, 255))
    return img


def paint(r):
    img, d = canvas(1, 1, (70, 70, 74))
    d.rectangle((0, 0, 26, 255), fill=(46, 46, 50))
    for i in range(9):
        d.rectangle((5, 8 + i * 22, 21, 24 + i * 22), fill=(110, 110, 116))
    n = noise(CELL, 4, 4, int(r.integers(999)))[:180, :200]
    a, b = r.random(3), r.random(3)
    pic = (np.round(n * 6) / 6)[..., None] * a + (1 - n[..., None]) * b * 0.6
    img.paste(Image.fromarray(np.round(np.clip(pic, 0, 1) * 255).astype(np.uint8)).resize((200, 180), Image.NEAREST), (40, 30))
    for i in range(16):
        d.rectangle((40 + i * 12, 224, 50 + i * 12, 240), fill=tuple(int(v) for v in r.integers(0, 255, 3)))
    return img


def terminal(r, fg, bg=(4, 6, 6)):
    img, d = canvas(1, 1, bg)
    words(d, (6, 6, 250, 250), r, [fg, tuple(int(v * 0.6) for v in fg)], line=8, indent=False)
    return img


def chat(r):
    img, d = canvas(1, 1, (18, 18, 22))
    d.rectangle((0, 0, 50, 255), fill=(28, 28, 34))
    words(d, (4, 8, 46, 250), r, [(130, 130, 150)], line=9, indent=False)
    nick = [(240, 120, 120), (120, 200, 240), (240, 210, 110), (150, 230, 150)]
    for i in range(26):
        y = 8 + i * 9
        d.rectangle((56, y, 56 + int(r.integers(14, 30)), y + 5), fill=nick[int(r.integers(4))])
        x = 92
        end = 92 + int(r.integers(30, 150))
        while x < end:
            w = int(r.integers(6, 26))
            d.rectangle((x, y, x + w, y + 5), fill=(200, 200, 205))
            x += w + 4
    d.rectangle((54, 242, 252, 253), outline=(80, 80, 95))
    return img


def glow():
    k = CELL
    sheet = Image.new("RGB", (8 * k, 8 * k), (0, 0, 0))
    r = np.random.default_rng(64)
    ready = ["", "    **** COMMODORE 64 BASIC V2 ****", "", " 64K RAM SYSTEM  38911 BASIC BYTES FREE", "", "READY."]
    listing = ready + ['LOAD"*",8,1', "", "SEARCHING FOR *", "LOADING", "READY.", "RUN"]
    prog = ["10 PRINT CHR$(205.5+RND(1));", "20 GOTO 10", "RUN"] + ["".join("/\\"[int(v)] for v in r.integers(0, 2, 38)) for _ in range(14)]
    themes = [((30, 30, 30), (0, 122, 204), [(86, 156, 214), (212, 212, 212), (206, 145, 120), (106, 153, 85), (220, 220, 170)]),
              ((40, 42, 54), (68, 71, 90), [(255, 121, 198), (248, 248, 242), (241, 250, 140), (139, 233, 253), (80, 250, 123)]),
              ((0, 43, 54), (7, 54, 66), [(133, 153, 0), (131, 148, 150), (38, 139, 210), (203, 75, 22), (42, 161, 152)]),
              ((250, 250, 250), (220, 220, 225), [(30, 30, 30), (160, 30, 160), (20, 90, 200), (0, 130, 60)]),
              ((39, 40, 34), (30, 31, 28), [(249, 38, 114), (248, 248, 242), (230, 219, 116), (102, 217, 239), (166, 226, 46)]),
              ((16, 16, 26), (36, 36, 60), [(130, 170, 255), (195, 232, 141), (199, 146, 234), (220, 220, 230)])]
    pictures = [
        c64(r, ready), c64(r, listing), c64(r, prog), workbench(r), workbench(r),
        tracker(r, (0, 0, 60), (170, 170, 255), (255, 255, 255)), tracker(r, (40, 40, 40), (200, 200, 200), (255, 180, 60)),
        tracker(r, (0, 0, 0), (60, 220, 90), (240, 240, 120)), commander(r), commander(r), effect("bars", r),
        terminal(r, (60, 255, 90)), terminal(r, (255, 176, 0)), paint(r), effect("floor", r), terminal(r, (170, 170, 170), (0, 0, 120)),
        *(code(r, t) for t in themes), *(code(r, themes[i]) for i in (0, 1, 4)),
        daw(r), daw(r), daw(r), browser(r), browser(r), browser(r, True), chat(r), chat(r), desktop(r), desktop(r), desktop(r),
        desktop(r), terminal(r, (220, 220, 220)), terminal(r, (120, 255, 160), (10, 20, 14)), paint(r),
        effect("plasma", r), effect("plasma", r), effect("tunnel", r), effect("fire", r), effect("mandel", r), effect("blobs", r),
        effect("stars", r), effect("floor", r),
    ]
    assert len(pictures) == S.PICTURES, len(pictures)
    for i, p in enumerate(pictures):
        sheet.paste(p.convert("RGB"), (i % 8 * k, i // 8 * k))
    d = ImageDraw.Draw(sheet)

    def fill(name, color):
        c, row, w, h = S.GLOW[name]
        d.rectangle((c * k, row * k, (c + w) * k - 1, (row + h) * k - 1), fill=color)
        return c * k, row * k, (c + w) * k, (row + h) * k

    fill("off", (3, 3, 4))
    box = fill("exit", (0, 150, 70))
    centred(d, box, "EXIT", font(150), (235, 255, 240))
    fill("white", (255, 255, 255))
    x0, y0, x1, y1 = fill("rainbow", (0, 0, 0))
    for x in range(x0, x1):
        t = (x - x0) / (x1 - x0) * 2 * math.pi
        d.line((x, y0, x, y1), fill=tuple(int(127 + 127 * math.sin(t + p)) for p in (0, 2.1, 4.2)))
    fill("warm", (255, 190, 110))
    x0, y0, x1, y1 = fill("lens", (0, 0, 0))
    for i in range(110, 0, -2):
        v = int(255 * (1 - i / 110) ** 0.6)
        d.ellipse((x0 + 128 - i, y0 + 128 - i, x0 + 128 + i, y0 + 128 + i), fill=(v, v, v))
    for name, color in (("red", (255, 20, 10)), ("green", (20, 255, 60)), ("blue", (30, 60, 255)), ("teal", (0, 170, 255)),
                        ("magenta", (255, 20, 130)), ("amber", (255, 120, 10)), ("violet", (120, 40, 255)), ("dim", (40, 40, 44))):
        fill(name, color)
    sheet.save(os.path.join(OUT, "party_glow_basecolor.png"))


def desk(size=2048):
    """The seat's table from above, 1.8 x 0.8 m, its near edge at the bottom; and the tower's deck, 7 x 4.1 m."""
    r = np.random.default_rng(5)
    h = size // 2
    # Grey laminate with a dark edge, scratches, and the rings of cups.
    speck = noise(size, 512, 2, 40)[:h] * 0.5 + noise(size, 8, 4, 41)[:h] * 0.5
    img = Image.fromarray(np.round(255 * np.clip(0.60 + 0.07 * (speck - 0.5), 0, 1)).astype(np.uint8)).convert("RGB")
    d = ImageDraw.Draw(img, "RGBA")
    for _ in range(260):
        x, y, a, n = r.random() * size, r.random() * h, r.random() * math.pi, r.random() * 90 + 10
        shade = int(r.integers(100, 210))
        d.line((x, y, x + n * math.cos(a), y + n * math.sin(a)), fill=(shade, shade, shade, 70), width=1)
    for _ in range(4):
        x, y, rad = r.random() * size * 0.9 + 60, r.random() * h * 0.5 + 60, r.integers(38, 46)
        d.ellipse((x - rad, y - rad, x + rad, y + rad), outline=(70, 50, 30, 60), width=4)
    d.rectangle((0, 0, size - 1, h - 1), outline=(28, 28, 30, 255), width=7)
    note = Image.new("RGBA", (230, 150), (236, 232, 214, 255))
    nd = ImageDraw.Draw(note)
    centred(nd, (0, 8, 230, 60), "SEAT 64", font(40), (30, 30, 30))
    centred(nd, (0, 62, 230, 100), "reserved · oldskool", font(20, bold=False), (60, 60, 60))
    centred(nd, (0, 104, 230, 140), "DEMARC PARTY 2026", font(18), (170, 40, 40))
    for x in (0, 190):
        nd.rectangle((x, 0, x + 40, 16), fill=(60, 60, 64, 255))
    note = note.rotate(-5, expand=True, resample=Image.BICUBIC)
    img.paste(note, (110, h - 250), note)
    top = np.asarray(img.convert("RGB")) / 255
    top_h = np.asarray(img.convert("L")) / 255
    # Dark plywood sheets of 1.25 x 2.5 m, scuffed, with tape.
    y, x = np.mgrid[0:h, 0:size]
    grain = noise(size, 256, 2, 42)[:h] * 0.5 + noise(size, 6, 4, 43)[:h] * 0.5
    seam = np.minimum(np.abs((x + 3) % int(size * 2.5 / 7) - 3), np.abs((y + 3) % int(h * 1.25 / 4.1) - 3)) < 2
    v = (0.085 + 0.05 * (grain - 0.5)) * np.where(seam, 0.35, 1.0)
    img = Image.fromarray(np.round(255 * np.clip(np.dstack([v * 1.25, v * 0.95, v * 0.75]), 0, 1)).astype(np.uint8))
    d = ImageDraw.Draw(img, "RGBA")
    for _ in range(500):
        x0, y0, a, n = r.random() * size, r.random() * h, r.random() * math.pi, r.random() * 70 + 6
        d.line((x0, y0, x0 + n * math.cos(a), y0 + n * math.sin(a)), fill=(120, 105, 90, 50), width=int(r.integers(1, 3)))
    d.line((300, 0, 340, 400, 900, 520, 2048, 560), fill=(8, 8, 8, 255), width=5)  # a cable, taped down
    for x0, y0 in ((330, 300), (620, 462), (1200, 532), (1700, 548)):
        d.rectangle((x0 - 28, y0 - 11, x0 + 28, y0 + 11), fill=(200, 200, 196, 255))
    deck = np.asarray(img.convert("RGB")) / 255
    save("party_desk_basecolor", np.vstack([top, deck]))
    height = np.vstack([top_h * 0.2, grain * 0.3 - seam * 0.5])
    save("party_desk_normal", normal_map(height, 1.5))
    save("party_desk_orm", orm(height.shape, 1.0, np.vstack([np.full((h, size), 0.42), np.full((h, size), 0.6)])))


def big_picture():
    """What the big screen shows in the renders, 4:3."""
    w, h = 1024, 768
    y, x = np.mgrid[0:h, 0:w]
    u, v = x / w, y / h
    sky = np.dstack([0.10 + 0.75 * v ** 2, 0.03 + 0.25 * v, 0.28 + 0.25 * v])
    d = 0.1 / np.maximum(v - 0.62, 1e-3)
    grid = ((np.abs(((u - 0.5) * d * 6) % 1 - 0.5) > 0.46) | (np.abs((d * 3) % 1 - 0.5) > 0.44))
    ground = np.where(grid[..., None], np.array([1.0, 0.25, 0.85]), np.array([0.05, 0.0, 0.12])) * np.clip((v - 0.62) * 6, 0.15, 1)[..., None]
    rgb = np.where((v > 0.62)[..., None], ground, sky)
    sun = (np.hypot(u - 0.5, (v - 0.47) * h / w) < 0.15) & (v < 0.62) & ((v * 60).astype(int) % 4 > 0)
    rgb = np.where(sun[..., None], np.dstack([np.ones_like(u), 0.9 - (v - 0.3) * 1.6, 0.25 + 0 * u]), rgb)
    img = Image.fromarray(np.round(np.clip(rgb, 0, 1) * 255).astype(np.uint8))
    dr = ImageDraw.Draw(img)
    centred(dr, (0, 40, w, 190), "OLDSKOOL DEMO", font(110), (255, 255, 255))
    centred(dr, (0, 180, w, 250), "COMPO · ENTRY #07", font(48), (120, 230, 255))
    img.save(os.path.join(OUT, "big_picture.png"))


if __name__ == "__main__":
    os.makedirs(OUT, exist_ok=True)
    floor()
    brick()
    roof()
    gear()
    desk()
    glow()
    big_picture()
    print("textures in", OUT)
