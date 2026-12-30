"""Paint the Model M's textures from layout.py and the baked occlusion: python make_textures.py <workdir> [flat.png]"""
import math
import os
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import layout as L

WORK = sys.argv[1]
N = L.TEX
CASE, PEARL, GREY = (203, 198, 181), (226, 222, 207), (178, 175, 163)
FAINT = (122, 122, 128)
PLATE, INK, GREEN, LABEL = (30, 28, 26), (52, 52, 54), (40, 120, 70), (186, 184, 174)
FONT = "/usr/share/fonts/gsfonts/NimbusSans-Regular.otf"
BOLD = "/usr/share/fonts/gsfonts/NimbusSans-Bold.otf"
SERIF = "/usr/share/fonts/gsfonts/NimbusRoman-Bold.otf"
_fonts = {}


def font(mm, s, path=FONT):
    """A font whose capitals are mm high at s texels per mm."""
    k = (round(mm * s / .72), path)
    if k not in _fonts:
        _fonts[k] = ImageFont.truetype(path, k[0])
    return _fonts[k]


class Chart:
    """Draws in mm on one chart: x right, y up."""

    def __init__(s, d, origin, y_top):
        s.d, (s.c, s.r, s.s), s.y_top = d, origin, y_top

    def px(s, x, y):
        return s.c + (x + L.HW) * s.s, s.r + (s.y_top - y) * s.s

    def rect(s, x0, x1, y0, y1, fill, r=0.0, outline=None, width=0.0):
        a, b = s.px(x0, y1), s.px(x1, y0)
        s.d.rounded_rectangle([a[0], a[1], b[0], b[1]], radius=r * s.s, fill=fill, outline=outline, width=max(1, round(width * s.s)) if outline else 0)

    def text(s, x, y, t, mm, fill=INK, anchor="ls", path=FONT):
        s.d.text(s.px(x, y), t, font=font(mm, s.s, path), fill=fill, anchor=anchor)

    def line(s, pts, w=0.35, fill=INK):
        s.d.line([s.px(*p) for p in pts], fill=fill, width=max(1, round(w * s.s)), joint="curve")

    def poly(s, pts, fill=INK):
        s.d.polygon([s.px(*p) for p in pts], fill=fill)

    def arrow(s, x, y, dx, dy, ln, head=1.3, w=0.35, fill=INK):
        """From (x, y), ln long along (dx, dy)."""
        ex, ey = x + dx * ln, y + dy * ln
        s.line([(x, y), (ex - dx * head * .6, ey - dy * head * .6)], w, fill)
        s.poly([(ex, ey), (ex - dx * head - dy * head * .55, ey - dy * head + dx * head * .55), (ex - dx * head + dy * head * .55, ey - dy * head - dx * head * .55)], fill)


def plan_a(a):
    return L.bed(a)[0]


def top_of(k):
    """A key's top face in its chart: x0, x1, a0, a1."""
    name, x, a, w, d, _ = k
    hw, hd = w / 2 - L.KEY_GAP / 2, d / 2 - L.KEY_GAP / 2
    side, front, rear = L.TOP_INSET
    return x - hw + side + .8, x + hw - side - .8, a - hd + front + .8, a + hd - rear - .8


DIRS = {"^": (0, 1), "v": (0, -1), "<": (-1, 0), ">": (1, 0)}


def legend(c, k):
    name = k[0]
    x0, x1, a0, a1 = top_of(k)
    kind, *v = L.LEGENDS[name]
    lx, ty = x0 + 1.0, a1 - 1.2  # left margin, top margin
    if kind == "letter":
        c.text(lx + .2, ty - 4.0, v[0], 4.0)
    elif kind == "two":
        c.text(lx + 1.6, ty - 3.0, v[0], 3.0, anchor="ms")
        c.text(lx + 1.6, a0 + 1.3, v[1], 3.6, anchor="ms")
    elif kind == "one":
        c.text(lx + 1.8, (ty if k[4] < 30 else (a0 + a1) / 2 + 2.0) - 3.6, v[0], 3.6, anchor="ms")
    elif kind == "pad":
        c.text(lx + .2, ty - 3.9, v[0], 3.9)
        if v[1] in DIRS:
            dx, dy = DIRS[v[1]]
            c.arrow(lx + 2.0 - dx * 1.5, a0 + 2.4 - dy * 1.4, dx, dy, 3.0 if dx else 2.8, head=1.2, w=.4, fill=FAINT)
        elif v[1]:
            c.text(lx, a0 + 1.3, v[1], 1.9, fill=FAINT)
    elif kind == "arrow":
        dx, dy = DIRS[v[0]]
        cx, cy = (x0 + x1) / 2, (a0 + a1) / 2
        c.arrow(cx - dx * 1.9, cy - dy * 1.9 + 1.0, dx, dy, 3.8, head=1.9, w=.55)
    elif kind in ("word", "green"):
        col = GREEN if kind == "green" else INK
        tx = lx
        if name == "BACKSPACE":
            c.arrow(lx + 5.5, ty - 1.4, -1, 0, 5.5)
            tx = lx + 7.0
        if name == "RETURN":
            c.line([(lx + 5.5, ty + .1), (lx + 5.5, ty - 1.4), (lx + 1, ty - 1.4)])
            c.arrow(lx + 2.5, ty - 1.4, -1, 0, 2.5)
            tx = lx + 7.5
        if name in ("LSHIFT", "RSHIFT"):
            ax, ay = lx + 1.7, ty - 3.2
            c.line([(ax - .8, ay), (ax - .8, ay + 1.6), (ax - 1.7, ay + 1.6), (ax, ay + 3.3), (ax + 1.7, ay + 1.6), (ax + .8, ay + 1.6), (ax + .8, ay), (ax - .8, ay)], .3)
            tx = lx + 4.4
        if name == "TAB":
            c.arrow(lx + 12.5, ty - .6, -1, 0, 6.0)
            c.line([(lx + 6.5, ty + .3), (lx + 6.5, ty - 1.5)])
            c.arrow(lx + 6.5, ty - 3.4, 1, 0, 6.0)
            c.line([(lx + 12.5, ty - 2.5), (lx + 12.5, ty - 4.3)])
        if k[4] > 30:
            ty = (a0 + a1) / 2 + 1.2
        for i, t in enumerate(v[0]):
            c.text(tx, ty - 2.3 - i * 3.3, t, 2.3, fill=col)


def paint(flat=False):
    img = Image.new("RGB", (N, N), CASE)
    d = ImageDraw.Draw(img)
    rough = Image.new("L", (N, N), 178)
    rd = ImageDraw.Draw(rough)
    # ---- the top
    t = Chart(d, L.CHART_TOP, L.DEPTH)
    for x0, x1, a0, a1 in L.WELLS:
        t.rect(x0, x1, plan_a(a0), plan_a(a1), PLATE)
    x0, x1, a0, a1 = L.LOCK
    y0, y1 = plan_a(a0), plan_a(a1)
    t.rect(x0, x1, y0, y1, LABEL, r=1.0, outline=(58, 58, 56), width=.9)
    Chart(rd, L.CHART_TOP, L.DEPTH).rect(x0, x1, y0, y1, 120)
    cell = (x1 - x0) / 3
    ln, lw, dx, da = L.LED
    for i, names in enumerate(L.LOCK_NAMES):
        cx = x0 + i * cell
        if i:
            t.line([(cx, y0), (cx, y1)], .7, (58, 58, 56))
        for j, s in enumerate(names):
            t.text(cx + dx, y1 - 5.0 - j * 3.4, s, 2.3)
        ly = plan_a(a0 + da)
        t.rect(cx + dx, cx + dx + ln, ly - lw / 2, ly + lw / 2, (46, 84, 50))
    bx, by, ra, rb, _ = L.BADGE
    a, b = t.px(bx - ra, by + rb), t.px(bx + ra, by - rb)
    d.ellipse([a[0] - 3, a[1] - 3, b[0] + 3, b[1] + 3], fill=(150, 148, 142))
    d.ellipse([a[0] + 3, a[1] + 3, b[0] - 3, b[1] - 3], fill=(176, 176, 174))
    t.text(bx, by, "IBM", 6.4, fill=(70, 72, 80), anchor="mm", path=SERIF)
    # ---- the keys
    kc = Chart(d, L.CHART_KEYS, L.KEYS_A)
    kr = Chart(rd, L.CHART_KEYS, L.KEYS_A)
    for k in L.KEYS:
        name, x, a, w, dd, col = k
        hw, hd = w / 2, dd / 2
        kc.rect(x - hw, x + hw, a - hd, a + hd, PEARL if col == L.PEARL else GREY)
        kr.rect(x - hw, x + hw, a - hd, a + hd, 150)
        legend(kc, k)
    for name, (c0, r0) in L.CHART_FRONT.items():
        S = L.FRONT_S
        d.rectangle([c0, r0, c0 + 20 * S, r0 + 16 * S], fill=GREY)
        rd.rectangle([c0, r0, c0 + 20 * S, r0 + 16 * S], fill=150)
        d.text((c0 + 10 * S, r0 + (L.KEY_TOP + 1 - 3.6) * S), L.FRONT[name], font=font(3.0, S), fill=GREEN, anchor="mm")
    if flat:
        return img
    # ---- the wrap: rear, underside, lip
    w = Chart(d, (L.CHART_WRAP[0], L.CHART_WRAP[1], 1.0), 0.0)
    sx, sw = L.CHART_WRAP[2], L.WRAP_ROWS / L.UNROLL_LEN
    P = lambda x, wv: (L.CHART_WRAP[0] + (x + L.HW) * sx, L.CHART_WRAP[1] + wv * sw)
    lx0, lx1, ly0, ly1 = L.UNDER_LABEL
    a, b = P(lx0, L.bottom_w(ly1)), P(lx1, L.bottom_w(ly0))
    # seen from below with the rear up, x is mirrored: the text is drawn on a tile and flipped
    tw, th = int(b[0] - a[0]), int(b[1] - a[1])
    S = 3
    tile = Image.new("RGB", (tw * S, th * S), (232, 230, 222))
    td = ImageDraw.Draw(tile)
    f = lambda mm, p=FONT: ImageFont.truetype(p, int(mm * sx * S / .72))
    for i, s in enumerate(("Part No  1391401", "ID No    0123456", "Date     29DEC88", "Plt No  J1      Model M", "Made in the USA")):
        td.text((14 * sx * S, (9 + i * 7.5) * sw * S), s, font=f(3.2, "/usr/share/fonts/liberation/LiberationMono-Regular.ttf"), fill=(60, 60, 70), anchor="ls")
    td.text((tw * S - 34 * sx * S, 16 * sw * S), "IBM", font=f(9, SERIF), fill=(40, 40, 46), anchor="ls")
    td.text((tw * S - 40 * sx * S, 36 * sw * S), "\u00a9 IBM Corp. 1984", font=f(2.4), fill=(40, 40, 46), anchor="ls")
    td.rectangle([0, 0, tw * S - 1, th * S - 1], outline=(150, 150, 146), width=3)
    tile = tile.resize((tw, th), Image.LANCZOS).transpose(Image.FLIP_LEFT_RIGHT)
    # the walk goes from the rear to the front as w grows, so the label's rear edge is its first row
    img.paste(tile, (int(a[0]), int(a[1])))
    rd.rectangle([a[0], a[1], b[0], b[1]], fill=110)
    B = lambda x, y: P(x, L.bottom_w(y))
    dark, edge = (150, 146, 132), (176, 171, 155)
    for x, y0, y1, lw in L.LEGS:  # folded: the leg in its recess, its hinge at the rear
        d.rectangle([*B(x - lw / 2 - 2, y1 + 2), *B(x + lw / 2 + 2, y0 - 2)], fill=edge, outline=dark, width=2)
        d.polygon([B(x - lw / 2, y1 - 30), B(x + lw / 2, y1 - 30), B(x + lw / 2, y0 + 8), B(x - lw / 2, y0)], fill=(212, 207, 190), outline=dark)
        d.rectangle([*B(x - lw / 2, y1), *B(x + lw / 2, y1 - 30)], fill=(196, 191, 174), outline=dark, width=2)
        d.rectangle([*B(x - 4, y1 - 1), *B(x + 4, y1 - 9)], fill=dark)
    for x, y in L.SCREWS:
        a2, b2 = B(x - 4.5, y + 4.5), B(x + 4.5, y - 4.5)
        d.ellipse([*a2, *b2], fill=dark)
        d.ellipse([a2[0] + 6, a2[1] + 6, b2[0] - 6, b2[1] - 6], fill=(96, 94, 88))
    for x, y in L.SLOTS:
        d.rectangle([*B(x - 6, y + 2), *B(x + 6, y - 2)], fill=(70, 68, 62))
    for name, col, rg in (("cable", (176, 173, 163), 150), ("rubber", (24, 24, 24), 235), ("case", CASE, 178), ("badge", (150, 148, 142), 120), ("cork", (190, 160, 105), 230)):
        c, r = L.SWATCH[name]
        d.rectangle([c, r, c + 100, r + 100], fill=col)
        rd.rectangle([c, r, c + 100, r + 100], fill=rg)
    return img, rough


def key_mask(n, fn, m=1.4):
    """An n x n float image, fn(x, a offsets in mm from the top's middle, half sizes) painted on every key's top."""
    out = np.zeros((n, n), np.float32)
    c, r, s = (v * n / N for v in L.CHART_KEYS)
    for k in L.KEYS:
        x0, x1, a0, a1 = top_of(k)
        x0, x1, a0, a1 = x0 - m, x1 + m, a0 - m, a1 + m
        c0, c1 = int(c + (x0 + L.HW) * s), int(c + (x1 + L.HW) * s) + 1
        r0, r1 = int(r + (L.KEYS_A - a1) * s), int(r + (L.KEYS_A - a0) * s) + 1
        xs = (np.arange(c0, c1) + .5 - c) / s - L.HW - (x0 + x1) / 2
        as_ = L.KEYS_A - (np.arange(r0, r1) + .5 - r) / s - (a0 + a1) / 2
        out[r0:r1, c0:c1] = fn(xs[None, :], as_[:, None], (x1 - x0) / 2, (a1 - a0) / 2)
    return out


def blur(a, k):
    for ax in (0, 1):
        for _ in range(k):
            a = (np.roll(a, 1, ax) + 2 * a + np.roll(a, -1, ax)) / 4
    return a


def main():
    if len(sys.argv) > 2:
        paint(flat=True).crop((0, 0, N, 3000)).save(sys.argv[2])
        return
    os.makedirs(os.path.join(HERE, "textures"), exist_ok=True)
    img, rough = paint()
    ao = np.load(os.path.join(WORK, "ao.npy"))[::-1]  # Blender's rows start at the bottom
    ao = np.clip(ao, 0, 1).copy()
    for c, r in L.SWATCH.values():  # shared by many faces
        ao[r // 2 - 4:r // 2 + 60, c // 2 - 4:c // 2 + 60] = 1
    rng = np.random.default_rng(7)
    base = np.asarray(img).astype(np.float32)
    big = np.asarray(Image.fromarray((ao * 255).astype(np.uint8)).resize((N, N), Image.BILINEAR)).astype(np.float32) / 255
    grain = blur(rng.standard_normal((N, N)).astype(np.float32), 1)
    big = blur(big, 3)
    base = base * (big[..., None] ** .3) * (1 + .012 * grain[..., None])
    Image.fromarray(np.clip(base, 0, 255).astype(np.uint8)).save(os.path.join(HERE, "textures", "modelm_basecolor.png"))
    # normal: the keys' dish (a trough from front to rear) and the grain, at 2048
    n = 2048
    s = L.CHART_KEYS[2] * n / N  # texels per mm
    dish = key_mask(n, lambda x, a, hw, hd: L.DISH * np.minimum(1.0, (x / (hw - 1.4)) ** 2) + 0 * a)
    on_key = key_mask(n, lambda x, a, hw, hd: 1.0 + 0 * x + 0 * a)
    g = blur(rng.standard_normal((n, n)).astype(np.float32), 1)
    r_s = np.asarray(rough.resize((n, n), Image.BILINEAR)).astype(np.float32)
    amp = np.where(r_s < 160, .008, .02)  # caps and labels are finer than the case
    grad = lambda h: ((np.roll(h, -1, 1) - np.roll(h, 1, 1)) / 2 * s, (np.roll(h, 1, 0) - np.roll(h, -1, 0)) / 2 * s)  # v is up
    top = key_mask(n, lambda x, a, hw, hd: 1.0 + 0 * x + 0 * a, -.25)  # the dish stays on the top face
    dx, dy = grad(blur(dish, 1))
    gx, gy = grad(g * amp)
    gx, gy = gx + dx * top, gy + dy * top
    nz = 1 / np.sqrt(1 + gx * gx + gy * gy)
    nm = np.stack([-gx * nz, -gy * nz, nz], -1)
    Image.fromarray(np.clip((nm * .5 + .5) * 255, 0, 255).astype(np.uint8)).save(os.path.join(HERE, "textures", "modelm_normal.png"))
    orm = np.zeros((n, n, 3), np.uint8)
    orm[..., 0] = np.clip(ao * 255, 0, 255)
    orm[..., 1] = np.clip(r_s + g * 6 + on_key * 0, 0, 255)
    Image.fromarray(orm).save(os.path.join(HERE, "textures", "modelm_orm.png"))


main()
