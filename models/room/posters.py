#!/usr/bin/env python3
"""Pack the images in posters/ into the poster atlas.
  python3 posters.py [image_dir]
Writes textures/posters_basecolor.png and posters.json. The slots' places in the
atlas depend on plan.POSTERS only, so shell.glb's geometry never changes."""

import json
import math
import os
import random
import sys

from PIL import Image, ImageChops, ImageDraw, ImageFilter

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import plan

SIZE = 4096
GUTTER = 16
FIX_H = 96  # strip at the bottom for tape and pins
TAPE = (GUTTER, SIZE - FIX_H + GUTTER, 192, 64)  # x, y, w, h
PINS = [(240 + 80 * i, SIZE - FIX_H + GUTTER, 64, 64) for i in range(4)]
PAPER = (240, 235, 220)
EXTS = (".png", ".jpg", ".jpeg", ".webp")
FRONT = (plan.SEAT[0], plan.ROOM[3], plan.SEAT[2])  # where the seat looks


def pack(scale):
    """Shelves, tallest first. None if it does not fit."""
    rows, out = [], {}
    order = sorted(plan.POSTERS, key=lambda p: (-p[5], -p[4]))
    for name, _, _, _, w, h, _ in order:
        pw, ph = int(w * scale), int(h * scale)
        for r in rows:
            if r["x"] + pw + GUTTER <= SIZE and ph <= r["h"]:
                break
        else:
            y = rows[-1]["y"] + rows[-1]["h"] + GUTTER if rows else GUTTER
            r = {"x": GUTTER, "y": y, "h": ph}
            rows.append(r)
            if y + ph + GUTTER > SIZE - FIX_H:
                return None
        if r["x"] + pw + GUTTER > SIZE:
            return None
        out[name] = (r["x"], r["y"], pw, ph)
        r["x"] += pw + GUTTER
    return out


def layout():
    lo, hi = 100.0, 8000.0
    for _ in range(40):
        mid = (lo + hi) / 2
        lo, hi = (mid, hi) if pack(mid) else (lo, mid)
    return pack(lo)


def centre(p):
    _, wall, c, z = p[:4]
    x0, x1, y0, y1 = plan.ROOM[:4]
    return {"left": (x0, c, z), "right": (x1, c, z), "front": (c, y1, z), "back": (c, y0, z)}[wall]


def assign(files):
    """Each image, in name order, takes the free slot nearest its shape; of
    equals, the one nearest to where the seat looks."""
    free = list(plan.POSTERS)
    used = {}
    for f in files:
        if not free:
            break
        try:
            with Image.open(f) as im:
                a = im.width / im.height
        except Exception as e:
            print("skipping", os.path.basename(f), e)
            continue
        best = min(free, key=lambda p: (round(abs(math.log(a / (p[4] / p[5]))), 3), math.dist(centre(p), FRONT)))
        free.remove(best)
        used[best[0]] = f
    return used


def folds(w, h, rnd):
    """Grey map, 128 flat: creases of a sheet that came folded."""
    m = Image.new("L", (w, h), 150)
    d = ImageDraw.Draw(m)
    nx, ny = (2, 4) if h > w else (4, 2)
    if max(w, h) < 1100:
        nx, ny = 2, 2
    for i in range(1, nx):
        x = w * i // nx + rnd.randint(-3, 3)
        d.line([(x, 0), (x, h)], fill=104, width=2)
        d.line([(x + 3, 0), (x + 3, h)], fill=172, width=3)
    for i in range(1, ny):
        y = h * i // ny + rnd.randint(-3, 3)
        d.line([(0, y), (w, y)], fill=104, width=2)
        d.line([(0, y + 3), (w, y + 3)], fill=172, width=3)
    return m.filter(ImageFilter.GaussianBlur(1.6))


def noise(w, h, rnd, amp):
    n = Image.frombytes("L", (w, h), rnd.randbytes(w * h))
    return n.point(lambda v: int(128 + (v - 128) * amp))


def shade(im, m, k):
    """Multiply im by a grey map around 128, at strength k."""
    m = m.point(lambda v: int(max(0, min(255, 255 + (v - 150) * 2 * k))))
    return ImageChops.multiply(im, Image.merge("RGB", (m, m, m)))


def blank(w, h, rnd):
    im = Image.new("RGB", (w, h), PAPER)
    cloud = noise(max(2, w // 200), max(2, h // 200), rnd, 0.5).resize((w // 8, h // 8), Image.BICUBIC)
    cloud = cloud.filter(ImageFilter.GaussianBlur(w // 60)).resize((w, h), Image.BICUBIC)
    im = shade(im, cloud, 0.05)
    edge = Image.new("L", (w, h), 110)
    ImageDraw.Draw(edge).rectangle([14, 14, w - 15, h - 15], fill=150)
    im = shade(im, edge.filter(ImageFilter.GaussianBlur(12)), 0.30)
    return shade(im, folds(w, h, rnd), 0.6)


def cover(src, w, h):
    s = max(w / src.width, h / src.height)
    im = src.resize((max(w, round(src.width * s)), max(h, round(src.height * s))), Image.LANCZOS)
    x, y = (im.width - w) // 2, (im.height - h) // 2
    return im.crop((x, y, x + w, y + h))


def paste(atlas, im, x, y):
    """Paste with the edge pixels drawn out into the gutter."""
    w, h = im.size
    g = GUTTER // 2
    for box, pos, size in (
        ((0, 0, w, 1), (x, y - g), (w, g)), ((0, h - 1, w, h), (x, y + h), (w, g)),
        ((0, 0, 1, h), (x - g, y), (g, h)), ((w - 1, 0, w, h), (x + w, y), (g, h)),
    ):
        atlas.paste(im.crop(box).resize(size), pos)
    for cx, cy, px, py in ((0, 0, x - g, y - g), (w - 1, 0, x + w, y - g), (0, h - 1, x - g, y + h), (w - 1, h - 1, x + w, y + h)):
        atlas.paste(im.getpixel((cx, cy)), (px, py, px + g, py + g))
    atlas.paste(im, (x, y))


def fixings(atlas, rnd):
    x, y, w, h = TAPE
    tape = Image.new("RGB", (w, h), (216, 200, 150))
    crepe = noise(w, 4, rnd, 0.8).resize((w, h), Image.NEAREST)
    tape = shade(tape, crepe, 0.18)
    paste(atlas, tape, x, y)
    for (x, y, w, h), (col, hi) in zip(PINS, (((184, 150, 70), 60), ((176, 36, 30), 70), ((226, 224, 214), 25), ((40, 76, 150), 70))):
        s = 4
        pin = Image.new("RGB", (w * s, h * s), col)
        d = ImageDraw.Draw(pin)
        c, r = w * s / 2, w * s * 0.47
        d.ellipse([c - r, c - r, c + r, c + r], fill=tuple(int(v * 0.78) for v in col))
        d.ellipse([c - r * 0.9, c - r * 0.9, c + r * 0.86, c + r * 0.86], fill=col)
        d.ellipse([c - r * 0.55, c - r * 0.6, c - r * 0.05, c - r * 0.15], fill=tuple(min(255, v + hi) for v in col))
        paste(atlas, pin.filter(ImageFilter.GaussianBlur(s)).resize((w, h), Image.LANCZOS), x, y)


def rect_uv(r):
    """glTF texture coordinates (origin at the top left): u0, v0, u1, v1."""
    x, y, w, h = r
    return [round(v / SIZE, 6) for v in (x, y, x + w, y + h)]


def main():
    src = sys.argv[1] if len(sys.argv) > 1 else os.path.join(HERE, "posters")
    files = sorted(os.path.join(src, f) for f in os.listdir(src) if f.lower().endswith(EXTS)) if os.path.isdir(src) else []
    slots = layout()
    used = assign(files)
    atlas = Image.new("RGB", (SIZE, SIZE), PAPER)
    info = []
    for p in plan.POSTERS:
        name, wall, _, _, w, h, tilt = p
        x, y, pw, ph = slots[name]
        rnd = random.Random(name)
        if name in used:
            with Image.open(used[name]) as im:
                tile = cover(im.convert("RGB"), pw, ph)
            tile = shade(tile, folds(pw, ph, rnd), 0.12)
        else:
            tile = blank(pw, ph, rnd)
        paste(atlas, tile, x, y)
        info.append({"node": name, "wall": wall, "centre": [round(v, 4) for v in centre(p)], "size": [w, h], "tilt": tilt,
                     "px": [x, y, pw, ph], "uv": rect_uv(slots[name]),
                     "image": os.path.basename(used[name]) if name in used else None})
    fixings(atlas, random.Random(0))
    os.makedirs(os.path.join(HERE, "textures"), exist_ok=True)
    atlas.save(os.path.join(HERE, "textures", "posters_basecolor.png"), optimize=True)
    doc = {"atlas": "textures/posters_basecolor.png", "atlas_size": SIZE, "material": "posters",
           "uv_origin": "top left, as in glTF", "tape": {"px": list(TAPE), "uv": rect_uv(TAPE)},
           "pins": [{"px": list(r), "uv": rect_uv(r)} for r in PINS], "slots": info}
    with open(os.path.join(HERE, "posters.json"), "w") as f:
        json.dump(doc, f, indent=1)
        f.write("\n")
    print("posters:", len(used), "of", len(plan.POSTERS), "slots filled;", len(files) - len(used), "images left over")
    for i in info:
        print(" ", i["node"], i["px"], i["image"] or "blank")


if __name__ == "__main__":
    main()
