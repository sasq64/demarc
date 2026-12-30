"""Paint the atlas: python3 -B make_textures.py <workdir with ao.npy>
Every chart is painted in mm as a colour and a height; the normal map comes from the height. The stand-in disks'
faces are the jacket as models/media paints it, with what its mesh has as holes and its label painted on."""

import importlib.util
import os
import sys

import numpy as np
from PIL import Image, ImageDraw

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
MEDIA = os.path.join(HERE, "..", "media")


def load(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


sys.modules["layout"] = load("layout", os.path.join(MEDIA, "layout.py"))  # media's make_textures imports its own
media = load("media_textures", os.path.join(MEDIA, "make_textures.py"))
F5 = sys.modules.pop("layout").Floppy525
sys.path.insert(0, HERE)
import layout as L

WORK = sys.argv[1]
N = L.SIZE
RECTS, _ = L.pack()
inside, box, disc, grain = media.inside, media.box, media.disc, media.grain

PLASTIC = np.array((0.78, 0.74, 0.64), np.float32)  # sRGB
STEEL = np.array((0.80, 0.80, 0.82), np.float32)
PAPER = np.array((0.925, 0.91, 0.863), np.float32)
HUES = ((0.77, 0.24, 0.19), (0.20, 0.38, 0.66), (0.24, 0.55, 0.38), (0.84, 0.59, 0.16))
FLAT = {"plastic": (PLASTIC, 0.5, 0, 0.9), "chrome": (STEEL, 0.25, 1, 0.9), "pin": (PLASTIC * 0.93, 0.45, 0, 0.9),
        "foot": (PLASTIC * 0.85, 0.6, 0, 0.6), "jacket": (media.JACKET, 0.62, 0, 0.8)}


def mix(p, m, color=None, rough=None, metal=None):
    if color is not None:
        p.color = p.color * (1 - m[..., None]) + np.asarray(color, np.float32) * m[..., None]
    if rough is not None:
        p.rough = p.rough * (1 - m) + rough * m
    if metal is not None:
        p.metal = p.metal * (1 - m) + metal * m


def plastic(chart, a, b, mpp):
    p = media.Paint(a, PLASTIC, 0.5)
    p.h += 0.012 * grain(a.shape, 11 + len(chart), 0.5, mpp)
    n, slot = L.RIBS
    ys = [L.FRONT_IN + (L.REST - L.FRONT_IN) * (i + 1) / (n + 1) for i in range(n)]
    if chart == "floor":  # a is x from the left, b is y: ridges across, and the slots the dividers' feet go in
        x = a - L.HW
        for y in ys:
            p.h += 0.8 * inside(np.abs(b - y) - 1.0, 0.8) * inside(np.abs(x) - 62, 1.0)
            for sx in (-1, 1):
                for dy in (-8.0, 8.0):
                    m = p.sink(box(x, b, sx * 60 - 1.1, sx * 60 + 1.1, y + dy - slot / 4, y + dy + slot / 4, 0.8), 1.0, PLASTIC * 0.45)
                    p.shade *= 1 - 0.5 * m
        for x0 in (-40.0, 0.0, 40.0):
            p.h += 0.5 * inside(np.abs(x - x0) - 0.8, 0.8) * inside(box(x, b, -70, 70, L.FRONT_IN + 6, L.REST - 6), 1.0)
    elif chart in ("in_left", "in_right"):  # grooves the dividers stand in
        y = a if chart == "in_left" else L.D - a
        for y0 in ys:
            c = y0 + (b - L.FLOOR) * 0.268
            m = p.sink(box(y, b, c - 1.0, c + 1.0, L.FLOOR - 5, L.FLOOR + 34, 0.8), 0.8)
            p.shade *= 1 - 0.25 * m
    elif chart in ("left", "right"):
        y = a if chart == "right" else L.D - a
        p.sink(np.abs(b - L.BELT) - 0.35, 0.25, soft=0.4)  # the mould's line
        r = np.hypot(y - L.HINGE[0], b - L.HINGE[1])
        p.h += 0.5 * inside(r - 6.5, 0.6)  # the boss around the pin
    elif chart == "back":
        p.sink(np.abs(b - L.BELT) - 0.35, 0.25, soft=0.4)
    elif chart == "front":
        p.sink(np.abs(b - L.BELT) - 0.35, 0.25, soft=0.4)
        x0, x1, z0, z1, _ = L.CATCH
        p.sink(box(a - L.HW, b, x0 - 1, x1 + 1, z0 - 1, z1 + 2, 1.0), 0.3)
    elif chart == "under":
        x = L.HW - a
        for fx, fy in L.FEET:
            p.h += 0.4 * inside(disc(x, b, fx, fy, L.FOOT_R + 2.5), 0.6)
    return p


def lock(chart, a, b, mpp):
    _, bezel, plug, _, _ = L.LOCK
    x, y = a - bezel - 1, b - bezel - 1
    r = np.hypot(x, y)
    p = media.Paint(a, STEEL, 0.22, 1.0)
    ring = inside(np.abs(r - plug - 0.3) - 0.3, 0.25)  # the gap around the plug
    p.h -= 0.5 * ring
    mix(p, ring, STEEL * 0.25, 0.6)
    p.h -= 0.35 * inside(r - plug, 0.3) * (r - plug) / (bezel - plug)  # the bezel falls off outwards
    p.rough += 0.04 * np.sin(r * 14) * inside(r - plug, 0.3)
    key = np.minimum(box(x, y, -0.9, 0.9, -4.6, 4.6, 0.5), box(x, y, -2.2, 2.2, -0.8, 0.8, 0.5))
    m = p.sink(key, 1.5, (0.03, 0.03, 0.03), 0.8, 0.0)
    p.shade *= 1 - 0.7 * m
    return p


def disk(chart, a, b, mpp):
    """The front of a floppy in its own axes."""
    v = int(chart[4:])
    x, y = a - L.DISK / 2, b - L.DISK / 2
    p = media.floppy525("jacket", "z+", x, y, mpp)
    r = np.hypot(x, y)
    surface = (0.16, 0.12, 0.10)
    slot = media.box(x, y, *F5.SLOT, (F5.SLOT[1] - F5.SLOT[0]) / 2 - 0.01)
    window = np.minimum(np.minimum(disc(x, y, 0, 0, F5.HUB), slot), disc(x, y, *F5.INDEX))
    m = p.sink(window, 0.5, surface, 0.22)
    p.shade *= 1 - 0.25 * m
    m = p.sink(disc(x, y, 0, 0, F5.DISK_HOLE), 0.6, (0.015, 0.015, 0.015), 0.9)
    p.shade *= 1 - 0.6 * m
    notch = box(x, y, F5.NOTCH[0], F5.X + 2, F5.NOTCH[1], F5.NOTCH[2])
    m = p.sink(notch, 0.6, (0.02, 0.02, 0.02), 0.9)
    p.shade *= 1 - 0.6 * m
    # the label: paper, a band of colour and ruled lines
    x0, x1, y0, y1 = F5.LABEL
    lab = inside(box(x, y, x0, x1, y0, y1, 1.2), 0.4)
    p.h += 0.05 * lab
    mix(p, lab, PAPER * (1 - 0.03 * v), 0.75)
    band = lab * inside(y1 - (y1 - y0) * 0.22 - y, 0.4)
    mix(p, band, HUES[v % len(HUES)])
    for i in range(4):
        ly = y0 + (y1 - y0) * 0.78 * (i + 1) / 5
        line = lab * inside(np.abs(y - ly) - 0.22, 0.3) * inside(box(x, y, x0 + 4, x1 - 4 - 9 * ((i * 3 + v) % 4), y0, y1), 0.4)
        mix(p, line, (0.25, 0.28, 0.40) if (i + v) % 3 else (0.55, 0.6, 0.7))
    return p


def painter(chart):
    return lock if chart == "lock" else disk if chart.startswith("disk") else plastic


def label():
    """The placeholder that the label's own material has in the file."""
    k = 8
    w, h = int(L.LABEL[0] * k), int(L.LABEL[1] * k)
    im = Image.new("RGB", (w, h), (236, 232, 220))
    d = ImageDraw.Draw(im)
    d.rectangle((0, 0, w - 1, 10 * k), fill=(36, 84, 168))
    d.rounded_rectangle((4 * k, 3 * k, 26 * k, 7 * k), radius=k, fill=(240, 240, 236))
    for y, n in ((19, 38), (27, 26), (35, 0)):
        d.line((4 * k, y * k, w - 4 * k, y * k), fill=(150, 160, 185), width=2)
        if n:
            d.rounded_rectangle((5 * k, (y - 5) * k, (5 + n) * k, (y - 1) * k), radius=k, fill=(50, 50, 70))
    d.rectangle((0, 0, w - 1, h - 1), outline=(120, 120, 120), width=3)
    return im.resize((512, 256), Image.LANCZOS)


def main():
    color = np.full((N, N, 3), 0.5, np.float32)
    normal = np.zeros((N, N, 3), np.float32)
    normal[..., 2] = 1
    rm = np.zeros((N, N, 2), np.float32)
    rm[..., 0] = 0.5
    shade = np.ones((N, N), np.float32)
    keep = np.zeros((N, N), bool)  # where the baked occlusion is not used
    for chart, r in RECTS.items():
        w, h = r.size()
        at = np.s_[r.y:r.y + h, r.x:r.x + w]
        if chart in L.FLATS:
            c, rough, metal, ao = FLAT[chart]
            color[at], rm[at], shade[at], keep[at] = c, (rough, metal), ao, True
            continue
        cols, rows = np.meshgrid(np.arange(r.x, r.x + w) + 0.5, np.arange(r.y, r.y + h) + 0.5)
        a, b = r.mm(cols, rows)
        f = painter(chart)(chart, a.astype(np.float32), b.astype(np.float32), r.mpp)
        slope_v, slope_u = np.gradient(f.h)
        nrm = np.dstack([-slope_u / r.mpp, slope_v / r.mpp, np.ones_like(f.h)])
        normal[at] = nrm / np.linalg.norm(nrm, axis=2, keepdims=True)
        cavity = np.clip((media.blurred(f.h, 1.2 / r.mpp) - f.h) * 1.5, 0, 0.5)
        color[at] = np.clip(f.color, 0, 1)
        rm[at] = np.dstack([np.clip(f.rough, 0.04, 1), np.clip(f.metal, 0, 1)])
        shade[at] = np.clip((1 - cavity) * f.shade, 0, 1)
        keep[at] = chart == "lock" or chart.startswith("disk")
    half = lambda v: v.reshape(N // 2, 2, N // 2, 2, *v.shape[2:]).mean((1, 3))
    ao = np.clip(np.load(os.path.join(WORK, "ao.npy"))[::-1], 0, 1)
    ao = np.where(half(keep.astype(np.float32)) > 0, 1.0, ao) * half(shade)
    nm = half(normal)
    nm /= np.linalg.norm(nm, axis=-1, keepdims=True)
    big = ao.repeat(2, 0).repeat(2, 1)
    lit = np.where(keep, 1.0, np.maximum(big, 0.02) ** 0.3)  # some of the bake goes into the colour, for what is lit without it
    out = os.path.join(HERE, "textures")
    os.makedirs(out, exist_ok=True)
    sv = lambda v, n: Image.fromarray((np.clip(v, 0, 1) * 255 + .5).astype(np.uint8)).save(os.path.join(out, n), optimize=True)
    sv(color * lit[..., None], "diskbox525_basecolor.png")
    sv(np.dstack([ao, half(rm)]), "diskbox525_orm.png")
    sv(nm * .5 + .5, "diskbox525_normal.png")
    label().save(os.path.join(out, "diskbox525_label.png"), optimize=True)


main()
