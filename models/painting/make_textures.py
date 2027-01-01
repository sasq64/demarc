"""Paint the picture, the frame and the lamp's brass:
uv run --no-project --with pillow --with numpy --with scipy python -B make_textures.py [picture.png]
The picture is made here from noise and brush strokes alone; no photo or artwork is read."""

import os
import sys

import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter, map_coordinates

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True
sys.path.insert(0, HERE)
import layout as L

F, S = np.float32, L.SIZE
rng = np.random.default_rng(1986)
PW, PH = L.PAINT
HORIZON = 0.53  # the far shore's waterline, from the top
MEAN = np.array((127, 167, 194), F) / 255


def srgb(h):
    return np.array([int(h[i:i + 2], 16) for i in (1, 3, 5)], F) / 255


def noise(shape, sy, sx=None):
    """Smooth noise of unit spread; wide ones are made small and enlarged."""
    sx = sy if sx is None else sx
    f = max(1, int(min(sy, sx) / 3))
    h, w = -(-shape[0] // f) + 2, -(-shape[1] // f) + 2
    a = gaussian_filter(rng.standard_normal((h, w)).astype(F), (sy / f, sx / f), mode="reflect")
    if f > 1:
        a = np.asarray(Image.fromarray(a).resize((w * f, h * f), Image.BICUBIC))
    a = a[:shape[0], :shape[1]]
    return (a / a.std()).astype(F)


def fbm(shape, sy, sx=None, octaves=5, fall=0.5):
    sx = sy if sx is None else sx
    a = sum(noise(shape, sy / 2 ** o, sx / 2 ** o) * fall ** o for o in range(octaves))
    return a / a.std()


def step(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def mix(a, b, t):
    t = np.asarray(t, F)[..., None]
    return a * (1 - t) + b * t


def ridge(peaks, base, rough, x):
    """A skyline, as rows: peaks of (where, how high, how wide) in shares of the picture."""
    u = x / PW
    r = np.zeros_like(u)
    for at, high, wide in peaks:
        side = np.where(u < at, wide * 0.8, wide * 1.25)  # steeper toward the light
        r = np.maximum(r, high * np.clip(1 - np.abs(u - at) / side, 0, 1) ** 1.15)
    jag = fbm((1, PW), 1, 50, 6, 0.55)[0] + 1.8 * noise((1, PW), 1, 110)[0]
    return (base - r) * PH + rough * jag * (0.35 + r * 6)


def mountain(img, line, foot, tones, grain, soft):
    """A range under its skyline, lit from the left: snow above, blue slopes below, haze at its foot."""
    ys, xs = np.mgrid[0:PH, 0:PW].astype(F)
    d = ys - line[None, :]
    frac = d / np.maximum(foot * PH - line[None, :], 1)
    lean = gaussian_filter(np.gradient(gaussian_filter(line, 12)), 10)[None, :]
    # Spurs that run down from the crest: those on the lit side go down to the left.
    spur = noise((PH, PW), 26, 9)
    a = map_coordinates(spur, [np.clip(d, 0, PH - 1), (xs + 0.62 * d) % PW], order=1)
    b = map_coordinates(spur, [np.clip(d, 0, PH - 1), (xs - 0.55 * d + 700) % PW], order=1)
    lit = step(-0.5, 0.5, -lean * 1.5 + 0.55 * a - 0.45 * b + 0.25 * grain)
    snow = step(0.12, -0.08, frac - 0.62 - 0.16 * fbm((PH, PW), 40, 30, 4) - 0.1 * a)
    snow_lit, snow_dark, rock_lit, rock_dark, low, haze = tones
    col = mix(mix(rock_dark, rock_lit, lit), mix(snow_dark, snow_lit, lit), snow)
    col = mix(col, low, step(0.45, 0.85, frac + 0.1 * grain) * 0.8)
    col = mix(col, haze, step(0.55, 1.05, frac) * soft)
    inside = step(-1.5, 1.5, d)
    return mix(img, col, inside), inside


SPRUCE_RAG = noise((512, 512), 2.2, 3.5)


def spruce(img, dark, x0, base, high, wide, far):
    """One spruce: tiers of drooping boughs, lit from the left."""
    n = max(5, int(high / 30))
    top = base - high
    y0, y1 = max(0, int(top) - 2), min(PH, int(base))
    xa, xb = max(0, int(x0 - wide - 6)), min(PW, int(x0 + wide + 6))
    if y1 <= y0 or xb <= xa:
        return
    ys, xs = np.mgrid[y0:y1, xa:xb].astype(F)
    t = np.clip((ys - top) / high, 0, 1)
    dx = xs - x0
    rag = map_coordinates(SPRUCE_RAG, [(ys * 0.9 + x0) % 512, (xs * 0.9 + base) % 512], order=1)
    tier = (t * n + 0.25 * rag + np.abs(dx) / wide * 0.9) % 1
    half = wide * t ** 0.85 * (0.3 + 0.7 * tier) + 2.5 * rag + 1.5
    mask = step(1.5, -1.5, np.abs(dx) - half) * step(0.0, 0.01, t)
    side = np.clip(-dx / np.maximum(half, 1), -1, 1)
    light = np.clip(0.42 + 0.38 * side + 0.7 * (tier - 0.5) + 0.3 * rag, 0, 1)
    c = mix(mix(srgb("#123238"), srgb("#1f5a58"), step(0.1, 0.6, light)), srgb("#62ad9c"), step(0.62, 0.95, light))
    c = mix(c, srgb("#7fa9bb"), far)
    at = np.s_[y0:y1, xa:xb]
    img[at] = mix(img[at], c, mask)
    dark[at] = np.maximum(dark[at], mask)


def target():
    """The picture before the brush: what each stroke takes its colour from, and the kind of each place."""
    ys, xs = np.mgrid[0:PH, 0:PW].astype(F)
    u, v = xs / PW, ys / PH
    hy = int(HORIZON * PH)

    # Sky, deeper at the top, with heaped clouds lit from the upper left.
    img = mix(srgb("#6aa2d8"), srgb("#dcebef"), np.clip(v / HORIZON, 0, 1) ** 0.75)
    c = fbm((PH, PW), 95, 190, 6, 0.55) + 0.35 * noise((PH, PW), 260, 420)
    c += 0.9 * np.exp(-((v - 0.2) / 0.13) ** 2) - 0.5
    dense = step(0.15, 1.1, c)
    top = c - np.roll(np.roll(c, 26, 0), 14, 1)
    cloud = mix(srgb("#a6bfd2"), srgb("#f8f8f3"), step(-0.25, 0.35, top + 0.25 * c - 0.1))
    img = mix(img, cloud, dense * 0.93)

    grain = fbm((PH, PW), 14, 14, 4)
    far = ridge([(0.08, 0.17, 0.2), (0.45, 0.2, 0.17), (0.93, 0.21, 0.22), (0.7, 0.13, 0.15)], 0.43, 9, xs[0])
    img, _ = mountain(img, far, 0.52, [srgb(h) for h in ("#e6eef5", "#a9c8dc", "#98b6c8", "#84a8c0", "#93b8cc", "#c8dde6")], grain, 0.9)
    near = ridge([(0.29, 0.31, 0.2), (0.6, 0.26, 0.17), (0.8, 0.19, 0.16), (0.14, 0.14, 0.14), (0.44, 0.16, 0.1)], 0.45, 13, xs[0])
    img, rock = mountain(img, near, HORIZON, [srgb(h) for h in ("#f7f9f8", "#8fb8d6", "#86a7b4", "#4b7896", "#55909a", "#bcd9de")], grain, 0.75)

    # The far shore: a low band of forest over a pale strand.
    shore = (HORIZON - 0.03) * PH - 9 * fbm((1, PW), 1, 40, 5, 0.6)[0] - 14 * np.clip(noise((1, PW), 1, 180)[0], 0, 2)
    band = step(-1.5, 1.5, ys - shore[None, :]) * (ys < hy)
    wood = mix(srgb("#2c6670"), srgb("#4f8f8c"), step(-0.6, 0.9, grain + 0.6 * noise((PH, PW), 3, 2)))
    img = mix(img, wood, band * 0.95)
    img = mix(img, srgb("#cfe0dc"), step(5, 0, np.abs(ys - hy + 2)) * 0.8)

    # The lake: what is over it, upside down and drawn out, in turquoise water.
    ripple = noise((PH, PW), 2.2, 70) + 0.6 * noise((PH, PW), 5, 160)
    depth = np.clip((ys - hy) / (PH - hy), 0, 1)
    src_y = np.clip(hy - (ys - hy) * 0.92 + 5 * ripple * depth, 0, hy - 1)
    src_x = np.clip(xs + 9 * ripple * (0.3 + depth), 0, PW - 1)
    mirror = np.stack([gaussian_filter(map_coordinates(img[..., k], [src_y, src_x], order=1), (5, 1.5)) for k in range(3)], -1)
    water = mix(srgb("#9cdcd6"), srgb("#4fb8bb"), step(0.0, 0.45, depth))
    water = mix(water, srgb("#3a9cae"), step(0.4, 1.0, depth))
    lake = mix(water, mirror, 0.62 - 0.27 * depth)
    lake = lake * (1 + 0.05 * ripple[..., None])
    glint = step(1.5, 2.4, noise((PH, PW), 1.3, 34) + 0.5 * ripple) * (0.25 + 0.75 * step(0.0, 0.5, depth))
    lake = mix(lake, srgb("#eef8f6"), glint * 0.8)
    still = step(1.1, 2.0, noise((PH, PW), 7, 300)) * 0.35  # bands where the wind does not reach
    lake = mix(lake, srgb("#a8e0dc"), still)
    water_at = (ys >= hy).astype(F)
    img = mix(img, lake, water_at)

    # The near shore: a bank in each lower corner and the spruces on it.
    dark = np.zeros((PH, PW), F)
    bank = (0.985 - 0.13 * np.exp(-((u - 0.03) / 0.16) ** 2) - 0.1 * np.exp(-((u - 1.0) / 0.1) ** 2)) * PH
    bank = bank[0] + 7 * fbm((1, PW), 1, 60, 5, 0.6)[0]
    ground = step(-2, 2, ys - bank[None, :])
    earth = mix(srgb("#1b4a4c"), srgb("#3f8578"), step(-0.5, 1.2, grain + noise((PH, PW), 2.5, 7)))
    img = mix(img, earth, ground)
    dark = np.maximum(dark, ground)
    trees = []
    for lo, hi, count, tall in ((0.0, 0.2, 13, (0.3, 0.78)), (0.87, 1.0, 8, (0.22, 0.5))):
        for _ in range(count):
            x = rng.uniform(lo, hi)
            edge = 1 - abs(x - (0.0 if lo == 0 else 1.0)) / (hi - lo)  # taller toward the picture's edge
            high = rng.uniform(*tall) * (0.45 + 0.55 * edge)
            trees.append((x * PW, high * PH))
    for x, high in sorted(trees, key=lambda t: t[1]):
        base = bank[int(np.clip(x, 0, PW - 1))] + rng.uniform(4, 30)
        spruce(img, dark, x, base, high, high * rng.uniform(0.15, 0.2), 0.0)
    kind = np.where(dark > 0.5, 3, np.where(water_at > 0, 2, np.where(rock > 0.5, 1, 0)))
    return np.clip(img, 0, 1), kind


def strokes(goal, kind):
    """Lay the picture down in brush strokes, wide ones first. Gives the paint and how thick it lies."""
    paint = np.stack([gaussian_filter(goal[..., k], 14) for k in range(3)], -1)
    paint = paint * 0.93 + 0.07 * srgb("#9fb6c4")
    thick = np.zeros((PH, PW), F)
    grey = gaussian_filter(goal @ np.array((0.3, 0.6, 0.1), F), 3)
    gy, gx = np.gradient(grey)
    along = np.arctan2(gx, -gy)  # an edge's own direction
    edge = np.hypot(gx, gy)
    swirl = noise((PH, PW), 90, 150)
    busy = gaussian_filter(edge, 6)
    odds = (busy / busy.sum()).ravel().astype(np.float64)
    odds /= odds.sum()

    def lay(count, length, width, opacity, body, where=None, tone=None, jitter=0.045):
        n = count
        if where == "busy":
            at = rng.choice(PH * PW, n, p=odds)
            cy, cx = np.divmod(at, PW)
        else:
            cy, cx = rng.integers(0, PH, n), rng.integers(0, PW, n)
        for y, x in zip(cy, cx):
            k = kind[y, x]
            if where is not None and where != "busy" and not where(y, x, k):
                continue
            ln = length * rng.uniform(0.6, 1.3)
            wd = width * rng.uniform(0.7, 1.25)
            if k == 2:
                th, ln = rng.normal(0, 0.05), ln * 1.5
            elif k == 3:
                th, ln = np.pi / 2 + rng.normal(0, 0.55), ln * 0.6
            elif edge[y, x] > 0.012:
                th = along[y, x] + rng.normal(0, 0.25)
            elif k == 1:
                th = 0.9 * np.sign(rng.normal()) + rng.normal(0, 0.3)
            else:
                th = 0.5 * swirl[y, x] + rng.normal(0, 0.3)
            r = int(ln / 2 + wd) + 2
            y0, y1, x0, x1 = max(0, y - r), min(PH, y + r + 1), max(0, x - r), min(PW, x + r + 1)
            dy, dx = np.ogrid[y0 - y:y1 - y, x0 - x:x1 - x]
            ca, sa = np.cos(th), np.sin(th)
            a = dx * ca + dy * sa
            b = -dx * sa + dy * ca + rng.normal(0, 0.12) * a * a / ln  # a stroke bends
            nb = 2 * int(wd) + 4
            hair = np.clip(gaussian_filter(rng.standard_normal(nb).astype(F), 0.8) * 1.6, -1, 1)
            reach = ln / 2 * (0.72 + 0.28 * rng.random(nb).astype(F))
            i = np.clip((b + wd + 2).astype(np.int32), 0, nb - 1)
            h = hair[i]
            m = np.clip((1 - np.abs(b) / wd) * 2.5, 0, 1) * np.clip((reach[i] - np.abs(a)) / 2.5, 0, 1)
            dry = 1 - 0.45 * np.clip((a / ln + 0.5), 0, 1) * (0.5 - 0.5 * h)  # the brush runs out
            alpha = (m * opacity * (0.8 + 0.2 * h) * dry).astype(F)
            c = goal[y, x] if tone is None else tone
            c = np.clip(c * (1 + rng.normal(0, jitter)) + rng.normal(0, jitter * 0.35, 3), 0, 1).astype(F)
            paint[y0:y1, x0:x1] += (c - paint[y0:y1, x0:x1]) * alpha[..., None]
            lump = m * (0.55 + 0.45 * h) + 0.5 * m * np.exp(-((np.abs(b) - wd * 0.8) / 1.3) ** 2)
            thick[y0:y1, x0:x1] += (lump * body - thick[y0:y1, x0:x1]) * np.clip(alpha * 1.1, 0, 1)

    lay(5000, 110, 26, 0.85, 0.5)
    lay(16000, 58, 13, 0.85, 0.6)
    lay(38000, 30, 6.5, 0.88, 0.7)
    lay(60000, 16, 3.6, 0.9, 0.8, "busy")
    lay(30000, 22, 4.5, 0.9, 0.8, lambda y, x, k: k in (1, 3))
    # Thick lights, last: on snow, on the clouds' tops and on the water.
    bright = goal.min(-1)
    lay(26000, 20, 4.5, 0.85, 1.5, lambda y, x, k: bright[y, x] > (0.86 if k != 2 else 0.8), jitter=0.02)
    lay(9000, 26, 2.6, 0.8, 1.3, lambda y, x, k: k == 2 and bright[y, x] > 0.55, srgb("#e9f6f4"), 0.03)
    return np.clip(paint, 0, 1), thick


def glaze(pic):
    """Bring the picture's mean to the colour asked for, a channel at a time, keeping black and white."""
    print('before the glaze', [round(float(c) * 255) for c in pic.reshape(-1, 3).mean(0)])
    for k in range(3):
        lo, hi = 0.3, 3.0
        for _ in range(30):
            g = (lo + hi) / 2
            lo, hi = (g, hi) if (pic[..., k] ** g).mean() > MEAN[k] else (lo, g)
        pic[..., k] **= (lo + hi) / 2
    return pic


def picture():
    goal, kind = target()
    paint, thick = strokes(goal, kind)
    return glaze(paint), gaussian_filter(thick, 0.7)


def fit(a, wide, high):
    planes = a[..., None] if a.ndim == 2 else a
    out = [np.asarray(Image.fromarray(planes[..., k].astype(F)).resize((wide, high), Image.LANCZOS)) for k in range(planes.shape[-1])]
    return np.stack(out, -1) if a.ndim == 3 else out[0]


def frame(h, w, shift):
    """Whitewashed wood, its grain along x; rows follow the moulding from its outer edge."""
    ys, xs = np.mgrid[0:h, 0:w].astype(F)
    bend = noise((h, w), 25, 260) * 6
    rings = map_coordinates(noise((h + 40, 64), 1.8, 20), [(ys + bend + shift) % (h + 40), xs * 0], order=1, mode="wrap")
    fibre = noise((h, w), 0.7, 40)
    ts = np.array(L.across(), F)
    t = (np.arange(h) + 0.5) / h * ts[-1]
    part = np.clip(np.searchsorted(ts, t) - 1, 0, len(ts) - 2)
    # Grey wash lies deeper in the cove and rubs off the bead and the edges, where a pale gilt shows.
    wash = np.array((0.75, 0.8, 0.92, 0.95, 0.8, 0.74, 1.08, 1.1, 0.86), F)[part]
    gilt = np.array((0, 0, 0.15, 0, 0, 0, 0.75, 0.9, 0.3), F)[part]
    wash, gilt = gaussian_filter(wash, 1.2)[:, None], gaussian_filter(gilt, 1.0)[:, None]
    col = srgb("#c4c0b4") * (1 + 0.05 * rings + 0.035 * fibre + 0.03 * noise((h, w), 30, 150))[..., None]
    pores = np.clip(noise((h, w), 0.6, 14) - 1.7, 0, 1)
    col = mix(col, srgb("#8d8a80"), 0.55 * pores)
    col = mix(col, srgb("#cdc6aa"), gilt * (0.75 + 0.25 * np.clip(noise((h, w), 2, 30), -1, 1)))
    col *= wash[..., None]
    # A reed cut along the flat, and the cove's round, for the normal map.
    flat = step(1.2, 0.0, np.abs(t - (ts[2] + ts[3]) / 2 - 2.5) / 1.0)[:, None]
    height = 0.03 * fibre + 0.025 * rings - 0.12 * pores - 0.5 * flat
    col *= (1 - 0.25 * flat)[..., None]
    rough = 0.55 + 0.05 * fibre - 0.12 * gilt
    ao = np.broadcast_to(np.clip(wash, 0, 1) ** 0.5, (h, w))
    return col, height, rough, ao


def brass(h, w):
    streak = noise((h, w), 0.6, 60)
    col = srgb("#d3ab58") * (1 + 0.05 * streak + 0.04 * noise((h, w), 12, 40))[..., None]
    return col, 0.015 * streak, 0.3 + 0.05 * streak, np.ones((h, w), F)


def main():
    col = np.ones((S, S, 3), F) * srgb("#b9b4a6")
    height, rough, ao, metal = np.zeros((S, S), F), np.full((S, S), 0.6, F), np.ones((S, S), F), np.zeros((S, S), F)
    sx, sy = L.CANVAS_AT[2] / L.CANVAS_W, L.CANVAS_AT[3] / L.CANVAS_H  # texels a mm on the canvas
    slope = np.ones((S, S, 2), F)

    def put(at, painted, is_metal=0.0, scale=(1.1, 1.1)):
        """With its edge drawn out into the gutter."""
        x, y, w, h = at
        g = 5
        to = np.s_[y - g if y > g else 0:y + h + g, x - g if x > g else 0:x + w + g]
        for whole, own in zip((col, height, rough, ao), painted):
            pad = ((y - to[0].start, g), (x - to[1].start, g))
            got = np.pad(own, pad + ((0, 0),) * (own.ndim - 2), "edge")
            whole[to] = got[:whole[to].shape[0], :whole[to].shape[1]]
        metal[to] = is_metal
        slope[to] = scale

    pic, thick = picture()
    x, y, w, h = L.CANVAS_AT
    pic, thick = np.clip(fit(pic, w, h), 0, 1), fit(thick, w, h)
    if len(sys.argv) > 1:
        Image.fromarray((fit(pic, PW // 2 * 2, PH // 2 * 2) * 255 + 0.5).clip(0, 255).astype(np.uint8)).save(sys.argv[1])
    ys, xs = np.mgrid[0:h, 0:w].astype(F)
    weave = np.sin(xs / sx * np.pi / 0.9) * np.sin(ys / sy * np.pi / 0.9)  # threads 0.9 mm apart
    away = np.minimum(np.minimum(xs, w - 1 - xs) / sx, np.minimum(ys, h - 1 - ys) / sy)
    shade = 1 - 0.35 * np.exp(-away / 7)
    lum = pic @ np.array((0.3, 0.6, 0.1), F)
    put(L.CANVAS_AT, (pic * (1 + 0.012 * weave)[..., None], 0.2 * thick + 0.02 * weave,
                      np.clip(0.62 - 0.1 * thick + 0.04 * weave, 0.4, 0.8), shade), scale=(sx, sy))
    print("picture: mean sRGB", [round(float(c) * 255, 1) for c in pic.reshape(-1, 3).mean(0)],
          "dark share", round(float((lum < 80 / 255).mean()), 3),
          "warm share", round(float((pic[..., 0] > pic[..., 2] + 0.06).mean()), 4))
    for at, shift in ((L.LONG_AT, 0), (L.SHORT_AT, 23)):
        put(at, frame(at[3], at[2], shift), scale=(at[2] / (L.W if at is L.LONG_AT else L.H), at[3] / L.across()[-1]))
    for at in (L.HOOD_AT, L.BRASS_AT):
        put(at, brass(at[3], at[2]), 1.0)
    for at, tone, r in ((L.WHITE_AT, "#e9e6dc", 0.45), (L.GLOW_AT, "#fbf6e6", 0.5)):
        one = np.ones((at[3], at[2]), F)
        put(at, (one[..., None] * srgb(tone), one * 0, one * r, one))

    # Heights are in mm; the charts have different texels to the mm each way.
    gy, gx = np.gradient(height)
    nm = np.stack([-gx * slope[..., 0], gy * slope[..., 1], np.ones_like(gx)], -1)
    nm = nm / np.linalg.norm(nm, axis=-1, keepdims=True) * 0.5 + 0.5
    col *= (ao ** 0.5)[..., None]
    for a, name in ((col, "basecolor"), (nm, "normal"), (np.stack([ao, rough, metal], -1), "orm")):
        Image.fromarray((np.clip(a, 0, 1) * 255 + 0.5).astype(np.uint8)).save(os.path.join(HERE, "textures", f"painting_{name}.png"))


main()
