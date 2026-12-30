"""A texture atlas of rectangles in mm, each with its own texel size. For the
models' layout.py; `desk/layout.py` has the same thing for itself."""

import math

PAD = 3


class Rect:
    def __init__(s, x, y, P, Q, mpp, rot, size):
        s.x, s.y, s.P, s.Q, s.mpp, s.rot, s.n = x, y, P, Q, mpp, rot, size

    def size(s):
        w, h = math.ceil(s.P / s.mpp) + 2 * PAD, math.ceil(s.Q / s.mpp) + 2 * PAD
        return (h, w) if s.rot else (w, h)

    def px(s, p, q):
        """Face coordinates in mm to atlas column and row. Works on arrays."""
        if s.rot:
            return s.x + PAD + (s.Q - q) / s.mpp, s.y + PAD + (s.P - p) / s.mpp
        return s.x + PAD + p / s.mpp, s.y + PAD + (s.Q - q) / s.mpp

    def mm(s, col, row):
        if s.rot:
            return s.P - (row - s.y - PAD) * s.mpp, s.Q - (col - s.x - PAD) * s.mpp
        return (col - s.x - PAD) * s.mpp, s.Q - (row - s.y - PAD) * s.mpp

    def uv(s, p, q):
        c, r = s.px(p, q)
        return c / s.n, 1 - r / s.n


def _pack(faces, density, fixed, size, scale):
    sky, out = [0] * size, {}
    mpp = lambda k: density[faces[k][2]] * (1 if faces[k][2] in fixed else scale)
    for key in sorted(faces, key=lambda k: -max(faces[k][:2]) / mpp(k)):
        P, Q, _ = faces[key]
        best = None
        for rot in (False, True):
            w, h = Rect(0, 0, P, Q, mpp(key), rot, size).size()
            x = 0
            while x + w <= size:
                y = max(sky[x:x + w])
                if y + h <= size and (best is None or (y + h, x) < best[0]):
                    best = ((y + h, x), x, y, rot, w, h)
                nx = x + 1
                while nx + w <= size and sky[nx] == sky[x]:
                    nx += 1
                x = nx
        if best is None:
            return None
        _, x, y, rot, w, h = best
        out[key] = Rect(x, y, P, Q, mpp(key), rot, size)
        sky[x:x + w] = [y + h] * w
    return out


def pack(faces, density, fixed=(), size=2048):
    """{key: (width, height in mm, class)} -> ({key: Rect}, scale). `density` is
    each class's mm per texel; all but the `fixed` classes are made coarser by
    `scale` until everything fits."""
    lo, hi = 0.3, 6.0
    for _ in range(14):
        mid = (lo + hi) / 2
        if _pack(faces, density, fixed, size, mid):
            hi = mid
        else:
            lo = mid
    return _pack(faces, density, fixed, size, hi), hi
