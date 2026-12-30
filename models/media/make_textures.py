"""Paint each model's atlas: python3 -B make_textures.py [model ...]
Every face is painted in the model's own mm as a colour and a height; the normal map and the occlusion come
from the height. The plastic that takes a tint (the `Shell` node) is a neutral grey."""

import os
import sys
import zlib

import numpy as np
from PIL import Image, ImageDraw

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import layout as L
from layout import C, F3, F5, K

GREY = np.array((0.80, 0.80, 0.80), np.float32)  # sRGB, what a tint is multiplied with
STEEL, GOLD = np.array((0.78, 0.78, 0.80), np.float32), np.array((0.86, 0.69, 0.32), np.float32)
SOFT = 0.3  # mm over which a step in height is spread


def inside(d, soft=SOFT):
    """1 where the distance d is below 0."""
    return np.clip(0.5 - d / soft, 0, 1)


def box(a, b, x0, x1, y0, y1, r=0.0):
    qx, qy = np.abs(a - (x0 + x1) / 2) - (x1 - x0) / 2 + r, np.abs(b - (y0 + y1) / 2) - (y1 - y0) / 2 + r
    return np.hypot(np.maximum(qx, 0), np.maximum(qy, 0)) + np.minimum(np.maximum(qx, qy), 0) - r


def disc(a, b, x, y, r):
    return np.hypot(a - x, b - y) - r


def blurred(h, px):
    """A Gaussian blur of px texels."""
    r = max(1, int(px * 3))
    k = np.exp(-0.5 * (np.arange(-r, r + 1) / px) ** 2).astype(np.float32)
    k /= k.sum()
    for axis in (0, 1):
        if h.shape[axis] > 1:
            pad = [(r, r) if i == axis else (0, 0) for i in (0, 1)]
            h = np.apply_along_axis(lambda v: np.convolve(v, k, "valid"), axis, np.pad(h, pad, "edge"))
    return h.astype(np.float32)


def grain(shape, seed, blur, mpp):
    """Noise about 0 with a deviation of 1, its grains blur mm wide."""
    n = np.random.default_rng(seed).normal(0, 1, shape).astype(np.float32)
    n = blurred(n, max(0.3, blur / mpp))
    return n / (n.std() + 1e-6)


class Paint:
    """One face: colour (sRGB), height in mm, roughness, metallic and extra shade."""

    def __init__(s, a, color, rough, metal=0.0):
        s.color = np.broadcast_to(np.asarray(color, np.float32), (*a.shape, 3)).copy()
        s.h = np.zeros(a.shape, np.float32)
        s.rough = np.full(a.shape, rough, np.float32)
        s.metal = np.full(a.shape, metal, np.float32)
        s.shade = np.ones(a.shape, np.float32)

    def sink(s, d, depth, color=None, rough=None, metal=None, soft=SOFT):
        m = inside(d, soft)
        s.h -= depth * m
        for field, value in (("color", color), ("rough", rough), ("metal", metal)):
            if value is not None:
                old = getattr(s, field)
                k = m[..., None] if field == "color" else m
                setattr(s, field, old * (1 - k) + np.asarray(value, np.float32) * k)
        return m


# ---------------------------------------------------------------- cassette

def cassette(piece, face, a, b, mpp):
    p = Paint(a, GREY, 0.35)
    p.h += 0.012 * grain(a.shape, 1, 0.3, mpp)
    if face == "y-":  # the edge the heads reach in at: a is x, b is z
        for x0, x1 in ((-5.5, 5.5), (-21.0, -11.5), (11.5, 21.0), (-30.0, -26.5), (26.5, 30.0)):
            m = p.sink(box(a, b, x0, x1, 2.6, 9.4, 0.4), 1.2, (0.09, 0.09, 0.09), 0.7)
            p.shade *= 1 - 0.6 * m
        tape = inside(box(a, b, -31, 31, *C.TAPE)) * inside(-p.h - 0.6)
        p.color = p.color * (1 - tape[..., None]) + np.array((0.2, 0.13, 0.09), np.float32) * tape[..., None]
        pad = inside(box(a, b, -2.6, 2.6, 4.4, 7.6, 0.3))
        p.color = p.color * (1 - pad[..., None]) + np.array((0.62, 0.5, 0.3), np.float32) * pad[..., None]
        return p
    back = face == "z-"
    if piece == "bulge":
        lines = 0.5 + 0.5 * np.cos(2 * np.pi * b / 1.1)
        p.h -= 0.13 * lines * inside(b - (-C.Y + 10.5)) * inside(-(b - (-C.Y + 1.2)))
        for sx in (-1, 1):
            for x, y, r in C.HOLES:
                p.h += 0.15 * inside(disc(a, b, sx * x, y, r + 0.8))
        if back:
            m = p.sink(disc(a, b, *C.SCREW_MID, 1.6), 0.6, (0.2, 0.2, 0.2))
            p.shade *= 1 - 0.5 * m
        return p
    p.sink(box(a, b, C.LABEL[0] - 1, C.LABEL[1] + 1, C.LABEL[2] - 1, C.LABEL[3] + 1, 1.0), 0.2)
    for sx in (-1, 1):
        p.h += 0.25 * inside(disc(a, b, sx * C.HUB[0], C.HUB[1], C.HUB_HOLE + 1.0))
    w = C.WINDOW
    p.h += 0.25 * inside(box(a, b, w[0] - 1.2, w[1] + 1.2, w[2] - 1.2, w[3] + 1.2, 0.8))
    if back:
        for x, y in C.SCREWS:
            m = p.sink(disc(a, b, x, y, 1.6), 0.6, (0.2, 0.2, 0.2))
            p.shade *= 1 - 0.5 * m
    return p


CASSETTE_FLAT = {"body": (GREY, 0.35, 0, 1.0), "bulge": (GREY, 0.35, 0, 1.0), "hub": ((0.9, 0.9, 0.88), 0.4, 0, 0.9),
                 "pack": ((0.17, 0.11, 0.08), 0.25, 0, 0.9), "roller": ((0.88, 0.88, 0.86), 0.4, 0, 0.9),
                 "pad": ((0.62, 0.5, 0.3), 0.9, 0, 0.9), "screw": ((0.12, 0.12, 0.13), 0.35, 1, 1.0)}


# ---------------------------------------------------------------- 5.25" floppy

JACKET = np.array((0.075, 0.075, 0.08), np.float32)


def floppy525(piece, face, a, b, mpp):
    p = Paint(a, JACKET, 0.62)
    g = grain(a.shape, 2, 0.35, mpp)
    p.h += 0.02 * g
    p.color *= (1 + 0.06 * grain(a.shape, 3, 1.5, mpp))[..., None]
    p.h += 0.08 * inside(disc(a, b, 0, 0, F5.HUB + 1.5), 1.0)  # the edge of the hole is pressed up
    if face == "z-":
        f = F5.X - F5.FLAP
        # the flaps folded over from the sides and the far edge, their corners cut at 45 degrees
        side = inside(f - np.abs(a)) * inside(np.abs(b) - np.abs(a), 0.4)
        top = inside(f - b) * inside(np.abs(a) - b, 0.4)
        p.h += 0.16 * np.maximum(side, top)
        for i in range(8):
            for sx in (-1, 1):
                m = p.sink(disc(a, b, sx * (F5.X - F5.DOTS), F5.X - 14.2 - 15.1 * i, 1.7), 0.3, JACKET * 0.5, 0.3)
                p.shade *= 1 - 0.35 * m
        for i in range(3):
            for sx in (-1, 1):
                p.sink(disc(a, b, sx * (F5.X - 14.5 - 9.5 * i), F5.X - 7.0, 1.6), 0.12, rough=0.4)
    return p


FLOPPY525_FLAT = {"jacket": (JACKET, 0.6, 0, 1.0), "disk": ((0.16, 0.12, 0.1), 0.22, 0, 0.75)}


# ---------------------------------------------------------------- 3.5" floppy

def floppy35(piece, face, a, b, mpp):
    if piece == "hub":
        cx, cy = F3.HUB
        p = Paint(a, STEEL, 0.32, 1.0)
        p.h += 0.25 * inside(disc(a, b, cx, cy, 9.3), 0.6)
        r = np.hypot(a - cx, b - cy)
        p.rough += 0.02 * np.sin(r * 9)
        for d in (box(a, b, cx - 2, cx + 2, cy - 2, cy + 2, 0.5), box(a, b, cx - 9.4, cx - 5.4, cy - 4.2, cy + 3.4, 0.6)):
            m = p.sink(d, 1.0, (0.05, 0.05, 0.05), 0.8, 0.0)
            p.shade *= 1 - 0.6 * m
        return p
    if piece == "shutter":
        p = Paint(a, STEEL, 0.34, 1.0)
        streak = grain((a.shape[0], 1), 5, 0.1, mpp) if abs(a[0, 0] - a[-1, 0]) > abs(a[0, 0] - a[0, -1]) else grain((1, a.shape[1]), 5, 0.1, mpp)
        p.rough += 0.025 * streak
        p.color *= (1.12 + 0.03 * streak)[..., None]
        p.h += 0.006 * streak  # brushed
        s, w = F3.SHUTTER, F3.SHUTTER_WINDOW
        p.h += 0.1 * inside(-box(a, b, s[0] + 0.9, s[1] - 0.9, s[2] + 0.9, s[3] + 5, 0.5))  # the pressed rim
        p.h += 0.1 * inside(box(a, b, w[0] - 0.9, w[1] + 0.9, w[2] - 0.9, w[3] + 0.9, 0.5))
        return p
    p = Paint(a, GREY, 0.5)
    p.h += 0.018 * grain(a.shape, 4, 0.3, mpp)
    p.sink(box(a, b, *F3.TRAVEL[:3], F3.Y + 3, 1.2), 0.3)
    if face == "z+":
        p.sink(box(a, b, *F3.RECESS[:2], F3.RECESS[2] - 3, F3.RECESS[3], 1.5), 0.25, rough=0.42)
        x, y0, y1 = F3.ARROW
        head = y1 - 3.6
        arrow = np.minimum(box(a, b, x - 1.1, x + 1.1, y0, head + 0.2), np.maximum(np.abs(a - x) * 0.95 + (b - y1) * 0.6, head - b))
        m = p.sink(arrow, 0.2)
        p.color *= (1 - 0.25 * m)[..., None]
        return p
    cx, cy = F3.HUB
    m = p.sink(disc(a, b, cx, cy, F3.HUB_GAP), 0.8, (0.3, 0.3, 0.3))
    p.shade *= 1 - 0.55 * m
    p.sink(box(a, b, *F3.BAND, 1.2), 0.25, rough=0.42)
    for sx in (-1, 1):
        p.sink(disc(a, b, sx * 39.0, 30.5, 1.7), 0.4)
        p.sink(disc(a, b, sx * 41.5, 37.5, 1.3), 0.4)
    h = F3.PROTECT
    p.sink(box(a, b, h[0] - 1, h[1] + 1, h[2] - 6.5, h[3] + 0.8, 0.4), 0.45)  # the slider's track
    return p


FLOPPY35_FLAT = {"shell": (GREY, 0.5, 0, 1.0), "shutter": (STEEL, 0.34, 1, 1.0), "hub": (STEEL, 0.32, 1, 1.0)}


# ---------------------------------------------------------------- C64 cartridge

def ribs(y):
    """1 on a rib, 0 between them, along the band."""
    t = (y - K.BAND[0]) / (K.BAND[1] - K.BAND[0]) * K.RIBS
    return inside(0.27 - np.abs(t - np.floor(t) - 0.5), 0.12)


def cartridge(piece, face, a, b, mpp):
    if piece == "pcb":  # a is x, b is y
        p = Paint(a, (0.66, 0.6, 0.42), 0.6)
        x = (a + K.PITCH * (K.FINGERS - 1) / 2) / K.PITCH
        finger = inside(np.abs(x - np.round(x)) * K.PITCH - 0.75, 0.2) * inside(np.abs(a) - K.PITCH * K.FINGERS / 2, 0.2)
        finger *= inside(b - (K.PCB[2] + 7.5), 0.3)
        p.color = p.color * (1 - finger[..., None]) + GOLD * finger[..., None]
        p.metal, p.rough = finger, 0.6 - 0.3 * finger
        p.h += 0.04 * finger
        return p
    p = Paint(a, GREY, 0.5)
    pebble = 0.022 * grain(a.shape, 6, 0.2, mpp)
    if face[0] == "z":  # a is x, b is y
        band = inside(box(a, b, -K.X - 5, K.X + 5, *K.BAND), 0.5)
        rib = ribs(b) * inside(K.X - K.RIB_IN - np.abs(a), 0.5)
        if face == "z+":
            p.h -= K.BAND_DEEP * band * (1 - rib)
            p.h += pebble * inside(b - K.BAND[0] + 0.5, 0.5)
            p.rough -= 0.12 * inside(K.BAND[0] - b, 0.5)
        else:
            p.h += pebble
            m = p.sink(disc(a, b, *K.SCREW), 2.0, (0.25, 0.25, 0.25), soft=0.5)
            p.shade *= 1 - 0.7 * m
            p.sink(box(a, b, -24, 24, -30, -8, 1.5), 0.2, rough=0.4)  # where a sticker with the number goes
        return p
    seam = inside(np.abs(b - K.T / 2) - 0.18, 0.2)
    p.h -= 0.2 * seam
    p.shade *= 1 - 0.3 * seam
    if face[0] == "x":  # a is y, b is z
        band = inside(box(a, b, *K.BAND, -5, K.T + 5), 0.5)
        p.h -= K.BAND_DEEP * band * (1 - ribs(a))
        p.h += pebble * inside(a - K.BAND[0] + 0.5, 0.5)
    elif face == "y-":
        p.h += pebble
    return p


CARTRIDGE_FLAT = {"shell": (GREY, 0.5, 0, 1.0), "mouth": (GREY * 0.8, 0.6, 0, 0.35), "pcb": ((0.66, 0.6, 0.42), 0.6, 0, 0.7)}

PAINT = {"cassette": (cassette, CASSETTE_FLAT), "floppy525": (floppy525, FLOPPY525_FLAT), "floppy35": (floppy35, FLOPPY35_FLAT),
         "cartridge": (cartridge, CARTRIDGE_FLAT)}


def atlas(model):
    paint, flat = PAINT[model]
    rects, _ = L.pack(model)
    n = L.SIZE
    color = np.full((n, n, 3), 0.5, np.float32)
    normal = np.zeros((n, n, 3), np.float32)
    normal[..., 2] = 1
    orm = np.full((n, n, 3), (1, 0.5, 0), np.float32)
    for (piece, face), r in rects.items():
        w, h = r.size()
        at = np.s_[r.y:r.y + h, r.x:r.x + w]
        if face == "flat":
            c, rough, metal, ao = flat[piece]
            color[at], orm[at] = c, (ao, rough, metal)
            continue
        cols, rows = np.meshgrid(np.arange(r.x, r.x + w) + 0.5, np.arange(r.y, r.y + h) + 0.5)
        p, q = r.mm(cols, rows)
        lo = L.PIECES[model][piece][1]
        i, j = L.AXES[face[0]]
        f = paint(piece, face, (lo[2 * i] + p).astype(np.float32), (lo[2 * j] + q).astype(np.float32), r.mpp)
        slope_v, slope_u = np.gradient(f.h)
        nrm = np.dstack([-slope_u / r.mpp, slope_v / r.mpp, np.ones_like(f.h)])
        normal[at] = nrm / np.linalg.norm(nrm, axis=2, keepdims=True)
        cavity = np.clip((blurred(f.h, 1.2 / r.mpp) - f.h) * 2.2, 0, 0.5)
        color[at] = np.clip(f.color, 0, 1)
        orm[at] = np.dstack([np.clip((1 - cavity) * f.shade, 0, 1), np.clip(f.rough, 0.04, 1), np.clip(f.metal, 0, 1)])
    os.makedirs(os.path.join(HERE, "textures"), exist_ok=True)
    save = lambda a, kind: Image.fromarray(np.round(a * 255).astype(np.uint8)).save(os.path.join(HERE, "textures", f"{model}_{kind}.png"))
    save(color, "basecolor")
    save(normal * 0.5 + 0.5, "normal")
    save(orm, "orm")


def label(model, node, w, h):
    """Paper with a band and ruled lines, until a label is drawn at runtime. It fills the square: the label's
    own shape is w x h mm."""
    n = L.LABEL_SIZE
    k = min(n / w, n / h)  # drawn in its own shape, then stretched over the square
    im = Image.new("RGB", (round(w * k), round(h * k)), (236, 232, 220))
    d = ImageDraw.Draw(im)
    hue = ((196, 60, 48), (52, 96, 168), (60, 140, 96), (214, 150, 40))[zlib.crc32((model + node).encode()) % 4]
    band = max(2.0, h * 0.2)
    d.rectangle((0, 0, im.width, band * k), fill=hue)
    lines = max(1, int((h - band - 2) // 6))
    for i in range(lines):
        y = (band + (h - band) * (i + 1) / (lines + 1)) * k
        d.line((3 * k, y, im.width - 3 * k, y), fill=(150, 160, 180), width=max(1, round(0.25 * k)))
    im.resize((n, n), Image.LANCZOS).save(os.path.join(HERE, "textures", f"{model}_{node.lower()}.png"))


if __name__ == "__main__":
    for model in sys.argv[1:] or PAINT:
        atlas(model)
        for node, (x0, x1, y0, y1, _, _) in L.LABELS[model].items():
            label(model, node, x1 - x0, y1 - y0)
        print("painted", model)
