"""The dirt on the monitor's glass, as how much of it covers each point:

    python3 glass.py glass.png
"""

import struct
import sys
import zlib

import numpy as np

W, H = 1024, 768
# Texels in a millimetre of the real monitor's glass.
MM = W / 272
rng = np.random.default_rng(1084)
Y, X = np.mgrid[0:H, 0:W].astype(np.float32)


def noise(across, down):
    """Smooth noise in 0..1, with that many cells each way."""
    grid = rng.random((down + 2, across + 2))
    u, v = X / W * across, Y / H * down
    i, j = u.astype(int), v.astype(int)
    u, v = ((t - t.astype(int)) for t in (u, v))
    u, v = (t * t * (3 - 2 * t) for t in (u, v))
    top = grid[j, i] * (1 - u) + grid[j, i + 1] * u
    low = grid[j + 1, i] * (1 - u) + grid[j + 1, i + 1] * u
    return top * (1 - v) + low * v


def clouds(size, octaves=4):
    layers = [noise(size << o, size * 3 // 4 << o) / 2**o for o in range(octaves)]
    return sum(layers) / sum(1 / 2**o for o in range(octaves))


def step(low, high, t):
    t = np.clip((t - low) / (high - low), 0, 1)
    return t * t * (3 - 2 * t)


def stroke(points, width):
    """How near each texel is to a line through `points`, 1 on it."""
    near = np.full((H, W), 1e9, np.float32)
    for (ax, ay), (bx, by) in zip(points, points[1:]):
        dx, dy = bx - ax, by - ay
        t = np.clip(((X - ax) * dx + (Y - ay) * dy) / (dx * dx + dy * dy + 1e-9), 0, 1)
        near = np.minimum(near, np.hypot(X - ax - t * dx, Y - ay - t * dy))
    return np.clip(1 - near / width, 0, 1)


# A film of dust, thicker where a cloth does not reach.
edge = np.minimum(np.minimum(X, W - X), np.minimum(Y, H - Y)) / MM
film = 0.007 + 0.016 * step(0.35, 0.75, clouds(4))
film += 0.035 * np.exp(-edge / 5) * (0.4 + clouds(12))

# What the cloth left, in arcs around an elbow.
radius = np.hypot(X - W * 0.75, Y - H * 2.1) / MM
arcs = np.interp(radius, np.arange(900) * 0.6, rng.random(900))
film += 0.014 * arcs * step(0.45, 0.7, clouds(3))

# Fingers: prints, and one that was dragged.
for x, y, angle, strength in [
    (0.80, 0.71, 0.5, 0.075),
    (0.845, 0.655, 0.35, 0.055),
    (0.13, 0.24, -0.6, 0.045),
]:
    dx, dy = (X - x * W) / MM, (Y - y * H) / MM
    u = dx * np.cos(angle) + dy * np.sin(angle)
    v = dy * np.cos(angle) - dx * np.sin(angle)
    inside = 1 - step(0.7, 1.0, np.hypot(u / 7.5, v / 10))
    ridges = np.hypot(u, (v + 4) * 0.6) + 5 * clouds(14, 2)
    ridges = 0.5 + 0.5 * np.sin(ridges * 2 * np.pi / 1.1)
    film += strength * inside * (0.45 + 0.55 * ridges) * step(0.3, 0.7, clouds(20, 3))
t = np.linspace(0, 1, 12)
smear = stroke(list(zip((0.30 + 0.17 * t) * W, (0.80 - 0.07 * t**2) * H)), 6 * MM)
film += 0.028 * step(0, 0.6, smear) * (0.3 + 0.7 * noise(6, 200)) * step(0.28, 0.40, X / W)

# Specks, fibres and fine scratches.
alpha = film
for _ in range(650):
    x, y = rng.random(2) * (W, H)
    size = 0.5 + rng.exponential(0.35)
    strength = min(0.02 + rng.exponential(0.035), 0.22)
    a, b = int(max(x - 6, 0)), int(max(y - 6, 0))
    part = np.s_[b : b + 13, a : a + 13]
    speck = np.exp(-((X[part] - x) ** 2 + (Y[part] - y) ** 2) / (2 * size * size))
    alpha[part] = np.maximum(alpha[part], strength * speck)
for count, length, bend, width, strength in [(7, 5, 0.4, 1.3, 0.12), (6, 22, 0.02, 1.0, 0.04)]:
    for _ in range(count):
        at, angle = rng.random(2) * (W, H), rng.uniform(0, 2 * np.pi)
        points = [at]
        for _ in range(8):
            angle += rng.normal(0, bend)
            at = at + np.array([np.cos(angle), np.sin(angle)]) * length * MM / 8
            points.append(at)
        alpha = np.maximum(alpha, strength * stroke(points, width))

# Keeps the film from showing its steps.
pixels = np.clip(alpha * 255 + rng.random((H, W)), 0, 255).astype(np.uint8)


def chunk(kind, data):
    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))


rows = b"".join(b"\0" + row.tobytes() for row in pixels)
with open(sys.argv[1], "wb") as f:
    f.write(b"\x89PNG\r\n\x1a\n")
    f.write(chunk(b"IHDR", struct.pack(">2I5B", W, H, 8, 0, 0, 0, 0)))
    f.write(chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b""))
print(f"{sys.argv[1]}: covers {pixels.mean() / 2.55:.1f}%, at most {pixels.max() / 2.55:.0f}%")
