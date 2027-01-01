"""Paint the dice's textures from layout.py's numerals: python3 make_textures.py
(needs pillow and numpy). The recess is a height field, painted four times
finer than the atlas: white where it is cut, its slope in the normal map."""

import os
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFont

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import layout as L
from atlas import PAD

SS = 4
ROUGH, ROUGH_PAINT = 0.3, 0.55


def stamp(nm, pxmm):
    """A numeral as a square mask, its digits' middle in the middle, turned."""
    em = nm["h"] / L.CAP * pxmm
    font = ImageFont.truetype(L.FONT, round(em))
    side = int(em * (len(nm["text"]) + 1))
    im = Image.new("L", (side, side), 0)
    ImageDraw.Draw(im).text((side / 2, side / 2), nm["text"], font=font, fill=255, anchor="mm")
    ink = im.crop(im.getbbox())
    ink = ink.resize((max(1, round(ink.width * nm["sx"] * em / round(em))), max(1, round(ink.height * em / round(em)))), Image.LANCZOS)
    side = 2 * int(1.5 * max(ink.size) / 2 + nm["h"] * pxmm) + 1
    im = Image.new("L", (side, side), 0)
    im.paste(ink, ((side - ink.width) // 2, (side - ink.height) // 2))
    if nm["bar"]:
        x0, y0, x1, y1 = (c * pxmm for c in nm["bar"])
        ImageDraw.Draw(im).rectangle((side / 2 + x0, side / 2 - y1, side / 2 + x1, side / 2 - y0), fill=255)
    im = im.rotate(nm["angle"], Image.BICUBIC)
    box = im.getbbox()
    return im.crop(box), box[0] - side / 2, box[1] - side / 2


def blur(a, sigma):
    n = int(3 * sigma) + 1
    k = np.exp(-0.5 * (np.arange(-n, n + 1) / sigma) ** 2)
    k /= k.sum()
    for axis in (0, 1):
        p = np.pad(a, [(n, n) if i == axis else (0, 0) for i in (0, 1)], mode="edge")
        a = sum(w * np.take(p, range(i, i + a.shape[axis]), axis=axis) for i, w in enumerate(k))
    return a


def chart(face, r):
    """Cut depth 0..1, white paint 0..1 and the normal of one face, at the atlas's texel size, upright."""
    x0, y0, x1, y1 = face["box"]
    w, h = int(np.ceil(r.P / r.mpp)), int(np.ceil(r.Q / r.mpp))
    pxmm = SS / r.mpp
    m = Image.new("L", (w * SS, h * SS), 0)
    for nm in face["numerals"]:
        s, dx, dy = stamp(nm, pxmm)
        at = (round((nm["x"] - x0) * pxmm + dx), round((y1 - nm["y"]) * pxmm + dy))
        assert at[0] > 0 and at[1] > 0 and at[0] + s.width < m.width and at[1] + s.height < m.height, "a numeral off its chart"
        m.paste(255, at, s)
    soft = blur(np.asarray(m, np.float32) / 255, L.WALL * pxmm)
    t = np.clip((soft - 0.5) / 0.45, 0, 1)  # the wall starts at the outline and slopes inwards
    cut = t * t * (3 - 2 * t)
    gy, gx = np.gradient(-L.DEPTH * cut)
    nrm = np.stack([-gx * pxmm, gy * pxmm, np.ones_like(gx)], -1)
    paint = np.clip((soft - 0.45) / 0.1, 0, 1)

    def down(a):
        return a.reshape(h, SS, w, SS, *a.shape[2:]).mean((1, 3))

    nrm = down(nrm / np.linalg.norm(nrm, axis=-1, keepdims=True))
    return down(cut), down(paint), nrm / np.linalg.norm(nrm, axis=-1, keepdims=True)


def main():
    rects, scale = L.pack()
    N = L.SIZE
    color = np.full((N, N, 3), 64, np.float32)
    orm = np.zeros((N, N, 3), np.float32)
    orm[..., 0], orm[..., 1] = 1, ROUGH
    normal = np.zeros((N, N, 3), np.float32)
    normal[..., 2] = 1
    white = np.array(L.WHITE, np.float32)
    for name in L.DICE:
        body = np.array(L.COLORS[name], np.float32)
        r = rects[name, "plain"]
        w, h = r.size()
        color[r.y:r.y + h, r.x:r.x + w] = body
        for i, face in enumerate(L.die(name).faces):
            r = rects[name, i]
            cut, paint, nrm = (np.pad(a, [(PAD, PAD), (PAD, PAD)] + [(0, 0)] * (a.ndim - 2), mode="edge") for a in chart(face, r))
            if r.rot:
                cut, paint, nrm = np.rot90(cut), np.rot90(paint), np.rot90(nrm)
                nrm = np.stack([-nrm[..., 1], nrm[..., 0], nrm[..., 2]], -1)
            h, w = cut.shape
            assert (w, h) == r.size()
            at = (slice(r.y, r.y + h), slice(r.x, r.x + w))
            color[at] = body + (white - body) * paint[..., None]
            normal[at] = nrm
            orm[at + (0,)] = 1 - 0.25 * cut - 0.25 * 4 * cut * (1 - cut)
            orm[at + (1,)] = ROUGH + (ROUGH_PAINT - ROUGH) * paint
    out = os.path.join(HERE, "textures")
    os.makedirs(out, exist_ok=True)
    Image.fromarray(np.rint(color).astype(np.uint8)).save(os.path.join(out, "dice_basecolor.png"), optimize=True)
    Image.fromarray(np.rint(orm * 255).astype(np.uint8)).save(os.path.join(out, "dice_orm.png"), optimize=True)
    Image.fromarray(np.rint((normal * 0.5 + 0.5) * 255).astype(np.uint8)).save(os.path.join(out, "dice_normal.png"), optimize=True)
    print("face texels per mm %.1f" % (1 / (L.DENSITY["face"] * scale)))


main()
