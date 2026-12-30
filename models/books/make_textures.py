"""Paint the books' textures: python3 make_textures.py
The front covers are the scans in covers/; spines, backs and pages are drawn."""

import os
import sys
import zlib

import numpy as np
from PIL import Image, ImageDraw, ImageFont

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import layout as L
from atlas import PAD

FONTS = "/usr/share/fonts/liberation/Liberation%s.ttf"
PAPER = (226, 219, 198)
# Where on the cover the binding's colour is taken (fractions) or the colour itself, and the spine: (text, font, colour, size as a share
# of the thickness), the last one set at the foot.
STYLE = {
    "Book_Hardware": ((0.5, 0.03), (("AMIGA HARDWARE REFERENCE MANUAL", "Sans-Bold", (20, 20, 24), 0.42), ("Addison-Wesley", "Sans-Regular", (20, 20, 24), 0.3))),
    "Book_System": ((0.06, 0.5), (("Amiga System Programmer's Guide", "Sans-Italic", (255, 255, 255), 0.42), ("Abacus", "Serif-Bold", (10, 10, 10), 0.4))),
    "Book_Step": ((0.035, 0.45), (("STEP-BY-STEP PROGRAMMING  COMMODORE 64", "Sans-Bold", (240, 170, 215), 0.5), ("DK", "Sans-Bold", (255, 255, 255), 0.5))),
    "Book_Reference": ((28, 132, 196), (("COMMODORE 64 PROGRAMMER'S REFERENCE GUIDE", "Serif-Bold", (255, 255, 255), 0.36), ("Commodore", "Sans-Bold", (255, 255, 255), 0.28))),
}


def font(name, mm, mpp):
    return ImageFont.truetype(FONTS % name, max(6, round(mm / mpp)))


def cover(book, size):
    im = Image.open(os.path.join(HERE, "covers", book[1] + ".jpg")).convert("RGB")
    want = book[2] / book[3]
    w, h = im.size
    if w / h > want:
        cut = round((w - h * want) / 2)
        im = im.crop((cut, 0, w - cut, h))
    else:
        cut = round((h - w / want) / 2)
        im = im.crop((0, cut, w, h - cut))
    return im.resize(size, Image.LANCZOS), im


def binding(book, im):
    if len(STYLE[book[0]][0]) == 3:
        return STYLE[book[0]][0]
    fx, fy = STYLE[book[0]][0]
    x, y = int(fx * im.width), int(fy * im.height)
    a = np.asarray(im.crop((x - 12, y - 12, x + 12, y + 12)), np.float32).reshape(-1, 3)
    return tuple(int(v) for v in np.median(a, 0))


def spine(book, size, mpp, color):
    im = Image.new("RGB", size, color)
    d = ImageDraw.Draw(im)
    t = book[4]
    (title, f1, c1, s1), (foot, f2, c2, s2) = STYLE[book[0]][1]
    edge = round(8 / mpp)
    foot_font = font(f2, t * s2, mpp)
    room = size[0] - 3 * edge - d.textlength(foot, font=foot_font)
    while d.textlength(title, font=font(f1, t * s1, mpp)) > room:
        s1 *= 0.96
    d.text((edge, size[1] / 2), title, font=font(f1, t * s1, mpp), fill=c1, anchor="lm")
    d.text((size[0] - edge, size[1] / 2), foot, font=foot_font, fill=c2, anchor="rm")
    return im


def back(book, size, mpp, color):
    """The binding's colour, a blurb too small to read and a bar code."""
    im = Image.new("RGB", size, color)
    d = ImageDraw.Draw(im)
    rng = np.random.default_rng(zlib.crc32(book[0].encode()))
    ink = (255, 255, 255) if sum(color) < 400 else (30, 30, 34)
    ink = tuple((a + 2 * b) // 3 for a, b in zip(color, ink))
    w, h = book[2], book[3]
    y, line = 30.0, 4.6
    for para in range(3):
        for i in range(int(rng.integers(4, 8))):
            end = w - 22 - (rng.uniform(10, 70) if i == 0 else rng.uniform(0, 6))
            x = 22.0 + (6 if i == 0 else 0)
            while x < end:
                n = min(rng.uniform(2, 11), end - x)
                d.rectangle((x / mpp, y / mpp, (x + n) / mpp, (y + 1.5) / mpp), fill=ink)
                x += n + 1.6
            y += line
        y += line
    bx, by = w - 62, h - 42
    d.rectangle((bx / mpp, by / mpp, (bx + 40) / mpp, (by + 24) / mpp), fill=(250, 250, 246))
    x = bx + 4.0
    while x < bx + 36:
        n = float(rng.choice((0.33, 0.66, 1.0)))
        d.rectangle((x / mpp, (by + 3) / mpp, (x + n) / mpp, (by + 19) / mpp), fill=(15, 15, 15))
        x += n + float(rng.choice((0.33, 0.66, 1.0)))
    return im


def pages(size, mpp, seed):
    """Paper seen from the side: a line a sheet, across the thickness."""
    rng = np.random.default_rng(seed)
    w, h = size
    fine = rng.uniform(0.86, 1.0, (h * 4, 1))
    rows = np.asarray(Image.fromarray((fine * 255).astype(np.uint8)).resize((1, h), Image.BOX), np.float32) / 255
    a = rows * (0.97 + 0.03 * rng.uniform(size=(h, w)))
    return Image.fromarray((a[..., None] * np.array(PAPER)).astype(np.uint8))


def main():
    rects, scale = L.pack()
    N = L.SIZE
    color = np.zeros((N, N, 3), np.uint8)
    color[:] = PAPER
    rough = np.full((N, N), 0.5, np.float32)
    for book in L.BOOKS:
        faces = {part: f for _, parts in L.pieces(book) for f, part in parts.items()}
        front_size = None
        for part, f in faces.items():
            r = rects[book[0], part]
            size = (r.size()[1], r.size()[0]) if r.rot else r.size()
            size = (size[0] - 2 * PAD, size[1] - 2 * PAD)
            if front_size is None:
                _, scan = cover(book, (8, 8))
                tint = binding(book, scan)
            ro = 0.38
            if part == "front":
                im = cover(book, size)[0]
            elif part == "back":
                im = back(book, size, r.mpp, tint)
            elif part == "spine":
                im = spine(book, size, r.mpp, tint)
            elif part in ("fore", "head", "tail"):
                im, ro = pages(size, r.mpp, zlib.crc32((book[0] + part).encode())), 0.9
            else:
                im = Image.new("RGB", size, PAPER if part == "inside" else tint)
                ro = 0.8 if part == "inside" else 0.5
            front_size = size
            if f in L.MIRRORED:
                im = im.transpose(Image.FLIP_LEFT_RIGHT)
            if r.rot:
                im = im.transpose(Image.ROTATE_90)
            a = np.pad(np.asarray(im), ((PAD, PAD), (PAD, PAD), (0, 0)), mode="edge")
            color[r.y:r.y + a.shape[0], r.x:r.x + a.shape[1]] = a
            rough[r.y:r.y + a.shape[0], r.x:r.x + a.shape[1]] = ro
    out = os.path.join(HERE, "textures")
    os.makedirs(out, exist_ok=True)
    Image.fromarray(color).save(os.path.join(out, "books_basecolor.png"), optimize=True)
    orm = np.stack([np.ones_like(rough), rough, np.zeros_like(rough)], -1)
    Image.fromarray((orm * 255 + .5).astype(np.uint8)).save(os.path.join(out, "books_orm.png"), optimize=True)
    flat = np.zeros((16, 16, 3), np.uint8)  # nothing on a book is in relief
    flat[:] = (128, 128, 255)
    Image.fromarray(flat).save(os.path.join(out, "books_normal.png"), optimize=True)
    print("atlas scale %.3f" % scale)


main()
