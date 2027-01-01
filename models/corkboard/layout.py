"""Shared dimensions, in mm. X is along the wall, -Y out from it, Z up; the origin is on the wall, behind the board's middle."""

W, H = 800.0, 500.0
FRAME = 22.0  # the width of its wood
DEPTH, CORK = 16.0, 8.0  # how far the frame and the cork are off the wall
# The frame across, from its outer edge: how far in, how far off the wall.
PROFILE = [(0, 0), (0, DEPTH - 1), (1, DEPTH), (FRAME - 1, DEPTH), (FRAME, DEPTH - 1), (FRAME, CORK)]
CORK_W, CORK_H = W - 2 * FRAME, H - 2 * FRAME
CELL = 50.0  # the light is by the vertex

SIZE = 2048
GUTTER = 12
TEXELS = (SIZE - 2 * GUTTER) / W  # a mm


def across():
    """How far along the profile each of its points is."""
    out = [0.0]
    for (a, b), (c, d) in zip(PROFILE, PROFILE[1:]):
        out.append(out[-1] + ((a - c) ** 2 + (b - d) ** 2) ** 0.5)
    return out


# The atlas, in mm from its lower left corner: where the cork is, and the lower edge of each side of the frame.
EDGE = GUTTER / TEXELS
CORK_AT = (EDGE, EDGE)
SIDES = [CORK_AT[1] + CORK_H + EDGE * 2 + i * (across()[-1] + EDGE * 2) for i in range(4)]


def uv(x, y):
    return x * TEXELS / SIZE, y * TEXELS / SIZE
