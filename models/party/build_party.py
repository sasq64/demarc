"""Build the party hall, bake its light and write party.blend and party.glb.
  blender -b -t 12 --python-exit-code 1 -P build_party.py -- [nobake] [only=wash|screens|big] [size=2048] [samples=192]
All of it is made here, from `plan.py`; the textures are `make_textures.py`'s. The lightmap's UVs are laid out
here too, so `nobake` needs the `size` of the last bake."""

import math
import os
import random
import sys

import bpy
import numpy as np
from mathutils import Matrix, Vector

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, HERE)
import plan as P
import swatches as S

OPTS = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
opt = lambda k, d: next((type(d)(o[len(k) + 1:]) for o in OPTS if o.startswith(k + "=")), d)
SIZE, SAMPLES, ONLY = opt("size", 2048), opt("samples", 192), opt("only", "")

# A lightmap holds light / LIGHT_MAX, sRGB encoded.
LIGHT_MAX = 4.0
# How much brighter than its picture a small screen shines on what is around it.
GLOW = 8.0
PAD, MIN_TEXELS = 2, 4
# An island with no texel this far from its edge is thin, and its light is smoothed that many times.
THIN, SMOOTH = 3, 8
TILES = {"floor": 4.0, "brick": 2.4, "roof": 1.0}

rnd = random.Random(2026)
X, Y, Z = Vector((1, 0, 0)), Vector((0, 1, 0)), Vector((0, 0, 1))


# ---------------------------------------------------------------- what the meshes are made with

class Fr:
    """A place and a turn."""

    def __init__(self, o=(0, 0, 0), yaw=0.0, pitch=0.0, m=None):
        self.m = Matrix.Translation(o) @ Matrix.Rotation(yaw, 4, "Z") @ Matrix.Rotation(pitch, 4, "X") if m is None else m

    def __call__(self, x, y, z):
        return self.m @ Vector((x, y, z))

    def dir(self, x, y, z):
        return self.m.to_3x3() @ Vector((x, y, z))

    def child(self, o, yaw=0.0, pitch=0.0):
        return Fr(m=self.m @ Fr(o, yaw, pitch).m)


W = Fr()
ISLANDS = []


class Island:
    """A patch of the lightmap: what is laid flat along `e1` and `e2`, in metres, `density` times as fine as
    the rest."""

    def __init__(self, o=(0, 0, 0), e1=X, e2=Y, density=1.0):
        self.o, self.e1, self.e2, self.density = Vector(o), Vector(e1).normalized(), Vector(e2).normalized(), density
        self.lo, self.hi = [1e9, 1e9], [-1e9, -1e9]
        ISLANDS.append(self)
        self.id = len(ISLANDS)

    def own(self, u, v):
        self.lo, self.hi = [min(self.lo[0], u), min(self.lo[1], v)], [max(self.hi[0], u), max(self.hi[1], v)]
        return self, u, v

    def at(self, p):
        d = p - self.o
        return d.dot(self.e1), d.dot(self.e2)

    def __call__(self, p):
        return self.own(*self.at(p))


class Faces:
    """Each face its own island."""

    def __init__(self, density=1.0):
        self.density = density


class Strip(Faces):
    """A tube's sides unrolled into one island."""


def use(island, centre=None, push=0.0):
    """Take the light of another's island: under each point, or `push` further out from `centre`, where that
    is not in the thing's own shadow."""
    def at(p):
        if centre is not None:
            d = Vector((p.x - centre.x, p.y - centre.y, 0))
            p = p + d.normalized() * push if d.length > 1e-6 else p
        return (island, *island.at(p))
    return at


def fixed(island, u, v):
    return lambda p: (island, u, v)


class Part:
    def __init__(self, name, material, baked=True):
        self.name, self.material, self.baked = name, material, baked
        self.pts, self.uv0, self.lm = [], [], []

    def face(self, pts, tex, lm):
        """Three or four corners, counted against the clock from outside: bottom left first for a picture."""
        if isinstance(lm, Faces):
            n = (pts[1] - pts[0]).cross(pts[-1] - pts[0]).normalized()
            lm = Island(pts[0], pts[1] - pts[0], n.cross(pts[1] - pts[0]), lm.density)
        uv, light = uvs(tex, pts), [lm(p) for p in pts]
        for a, b, c in ((0, 1, 2), (0, 2, 3))[:len(pts) - 2]:
            self.pts += [pts[a], pts[b], pts[c]]
            self.uv0 += [uv[a], uv[b], uv[c]]
            self.lm += [light[a], light[b], light[c]]
        return lm


def uvs(tex, pts):
    kind = tex[0]
    if kind in ("fit", "glow", "crop", "desk"):
        l, t, r, b = S.rect({"glow": S.GLOW, "desk": S.DESK}.get(kind, S.GEAR), tex[1], 0.004)
        if kind == "crop":
            w, h = (r - l) * 0.45, (b - t) * 0.45
            l, t = l + rnd.random() * (r - l - w), t + rnd.random() * (b - t - h)
            r, b = l + w, t + h
        return [(l, 1 - b), (r, 1 - b), (r, 1 - t), (l, 1 - t)][:len(pts)] if len(pts) == 4 else [(l, 1 - b), (r, 1 - b), ((l + r) / 2, 1 - t)]
    if kind == "axes":
        return [(p.dot(tex[2]) / tex[1], p.dot(tex[3]) / tex[1]) for p in pts]
    n = (pts[1] - pts[0]).cross(pts[-1] - pts[0])
    axis = max(range(3), key=lambda i: abs(n[i]))
    a, b = ((1, 2), (0, 2), (0, 1))[axis]
    return [(p[a] / tex[1], p[b] / tex[1]) for p in pts]


def box(part, fr, x0, x1, y0, y1, z0, z1, tex, lm, faces="xXyYzZ"):
    """Lower case is the side at the low end of an axis. `tex` may be a dict by side, with "*" for the rest."""
    corners = {
        "Z": ((x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1)),
        "z": ((x0, y1, z0), (x1, y1, z0), (x1, y0, z0), (x0, y0, z0)),
        "y": ((x0, y0, z0), (x1, y0, z0), (x1, y0, z1), (x0, y0, z1)),
        "Y": ((x1, y1, z0), (x0, y1, z0), (x0, y1, z1), (x1, y1, z1)),
        "x": ((x0, y1, z0), (x0, y0, z0), (x0, y0, z1), (x0, y1, z1)),
        "X": ((x1, y0, z0), (x1, y1, z0), (x1, y1, z1), (x1, y0, z1)),
    }
    out = {}
    for side in faces:
        t = tex.get(side, tex.get("*")) if isinstance(tex, dict) else tex
        out[side] = part.face([fr(*c) for c in corners[side]], t, lm)
    return out


def ring(radius, sides):
    return [(radius * math.cos(i * 2 * math.pi / sides), radius * math.sin(i * 2 * math.pi / sides)) for i in range(sides)]


def bar(w, h):
    return [(-w / 2, -h / 2), (w / 2, -h / 2), (w / 2, h / 2), (-w / 2, h / 2)]


def tube(part, a, b, section, tex, lm, up=Z):
    """Sides only, around the line from `a` to `b`."""
    a, b = Vector(a), Vector(b)
    d = (b - a).normalized()
    s = up.cross(d)
    s = s.normalized() if s.length > 1e-4 else X.copy()
    t = d.cross(s)
    island = Island(density=lm.density) if isinstance(lm, Strip) else None
    around, n = 0.0, len(section)
    for i in range(n):
        (s0, t0), (s1, t1) = section[i], section[(i + 1) % n]
        step = math.hypot(s1 - s0, t1 - t0)
        pts = [a + s * s0 + t * t0, a + s * s1 + t * t1, b + s * s1 + t * t1, b + s * s0 + t * t0]
        if island:
            marks = iter([(0, around), (0, around + step), ((b - a).length, around + step), ((b - a).length, around)])
            part.face(pts, tex, lambda p: island.own(*next(marks)))
        else:
            part.face(pts, tex, lm)
        around += step
    return island


def truss(part, a, b, size, density):
    """A box truss of aluminium: four chords and a zigzag on each side."""
    a, b = Vector(a), Vector(b)
    d, length = (b - a).normalized(), (b - a).length
    s = Z.cross(d)
    s = s.normalized() if s.length > 1e-4 else X.copy()
    t, h = d.cross(s), size / 2
    chords = {}
    for cs, ct in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
        off = s * cs * h + t * ct * h
        chords[cs, ct] = tube(part, a + off, b + off, bar(0.05, 0.05), ("crop", "alu"), Strip(density))
    bays = max(1, round(length / size))
    for side, (c0, c1) in enumerate((((-1, -1), (1, -1)), ((1, -1), (1, 1)), ((1, 1), (-1, 1)), ((-1, 1), (-1, -1)))):
        island = chords[c0]
        for i in range(bays):
            u0, u1 = length * i / bays, length * (i + 1) / bays
            p0, p1 = (c0, c1) if (i + side) % 2 else (c1, c0)
            lm = fixed(island, (u0 + u1) / 2, 0.1)
            tube(part, a + d * u0 + s * p0[0] * h + t * p0[1] * h, a + d * u1 + s * p1[0] * h + t * p1[1] * h,
                 ring(0.014, 3), ("crop", "alu"), lm, up=s if side % 2 == 0 else t)


FLOOR = Part("Floor", "floor")
WALLS = Part("Walls", "brick")
ROOF = Part("Roof", "roof")
BUILT = Part("Structure", "gear")
NEAREST = Part("Tower", "desk")
TABLES = Part("Tables", "gear")
CHAIRS = Part("Chairs", "gear", baked=False)
GEAR = Part("Gear", "gear", baked=False)
LIT = Part("Glow", "glow", baked=False)
PARTS = (FLOOR, WALLS, ROOF, BUILT, NEAREST, TABLES, CHAIRS, GEAR, LIT)
crop = lambda name: ("crop", name)
fit = lambda name: ("fit", name)
glow = lambda name: ("glow", name)
SPOTS = []  # the lamps of `plan.WASH`, where their light leaves them
x0, x1, y0, y1, _, EAVES = P.HALL


# ---------------------------------------------------------------- the hall

def hall():
    global GROUND
    v = Vector
    GROUND = FLOOR.face([v((x0, y0, 0)), v((x1, y0, 0)), v((x1, y1, 0)), v((x0, y1, 0))], ("tile", TILES["floor"]), Faces(1.0))
    brick = ("tile", TILES["brick"])
    WALLS.face([v((x0, y0, 0)), v((x0, y1, 0)), v((x0, y1, EAVES)), v((x0, y0, EAVES))], brick, Faces(0.8))
    WALLS.face([v((x1, y1, 0)), v((x1, y0, 0)), v((x1, y0, EAVES)), v((x1, y1, EAVES))], brick, Faces(0.8))
    WALLS.face([v((x1, y0, 0)), v((x0, y0, 0)), v((x0, y0, EAVES)), v((x1, y0, EAVES))], brick, Faces(0.8))
    WALLS.face([v((x0, y1, 0)), v((x1, y1, 0)), v((x1, y1, EAVES)), v((x0, y1, EAVES))], brick, Faces(0.35))
    WALLS.face([v((x1, y0, EAVES)), v((x0, y0, EAVES)), v((0, y0, P.RIDGE))], brick, Faces(0.4))
    WALLS.face([v((x0, y1, EAVES)), v((x1, y1, EAVES)), v((0, y1, P.RIDGE))], brick, Faces(0.3))
    for side in (-1, 1):
        x = side * x1
        slope = Vector((-side * x1, 0, P.RIDGE - EAVES)).normalized()
        pts = [v((x, y0, EAVES)), v((x, y1, EAVES)), v((0, y1, P.RIDGE)), v((0, y0, P.RIDGE))]
        ROOF.face(pts if side < 0 else [pts[1], pts[0], pts[3], pts[2]], ("axes", TILES["roof"], Y, slope), Faces(0.45))
        for k in range(1, 6):
            at = v((x, 0, EAVES)) + v((-x, 0, P.RIDGE - EAVES)) * (k / 6) - Z * 0.13
            tube(BUILT, at + Y * y0, at + Y * y1, bar(0.1, 0.18), crop("steel"), Strip(0.3))
    depth, width = P.COLUMN
    steel = crop("steel")
    for y in P.FRAMES:
        for side in (-1, 1):
            xa, xb = sorted((side * x1, side * (x1 - depth)))
            box(BUILT, W, xa, xb, y - width / 2, y + width / 2, 0, EAVES, steel, Faces(0.7), "yY" + ("x" if side > 0 else "X"))
            led = ("teal", "blue", "violet")[P.FRAMES.index(y) % 3]
            xl = side * (x1 - depth - 0.03)
            box(LIT, W, xl - 0.025, xl + 0.025, y - 0.025, y + 0.025, 3.0, 9.0, glow(led), use(GROUND), "yY" + ("x" if side > 0 else "X"))
        # The roof truss: a chord from eave to eave, two rafters, posts and struts.
        left, n = x0 + depth, 6
        span = -left
        low = lambda i: Vector((left + span * i / n if i <= n else span * (i - n) / n, y, P.CHORD))
        high = lambda i: Vector((low(i).x, y, EAVES + (P.RIDGE - EAVES) * (1 - abs(low(i).x) / x1) - 0.32))
        sec = bar(0.16, 0.16)
        tube(BUILT, low(0), low(2 * n), bar(0.2, 0.3), steel, Strip(0.5))
        tube(BUILT, high(0), high(n), bar(0.2, 0.24), steel, Strip(0.5), up=Y)
        tube(BUILT, high(n), high(2 * n), bar(0.2, 0.24), steel, Strip(0.5), up=Y)
        for i in range(1, 2 * n):
            tube(BUILT, low(i), high(i), sec, steel, Strip(0.5), up=Y)
        for i in range(n):
            tube(BUILT, low(i), high(i + 1), sec, steel, Strip(0.5), up=Y)
            tube(BUILT, low(2 * n - i), high(2 * n - i - 1), sec, steel, Strip(0.5), up=Y)
    # Windows in every bay of the long walls, dark at night, and the doors with their signs.
    ends = (y0,) + P.FRAMES + (y1,)
    for a, b in zip(ends, ends[1:]):
        y = (a + b) / 2
        if y > P.STAGE[2] - 1:
            continue
        for side in (-1, 1):
            x = side * (x1 - 0.03)
            pts = [v((x, y + side * 1.6, 5.5)), v((x, y - side * 1.6, 5.5)), v((x, y - side * 1.6, 11.5)), v((x, y + side * 1.6, 11.5))]
            BUILT.face(pts, fit("window"), Faces(0.5))
    for side, y in ((-1, -19.25), (1, -19.25), (-1, 8.25), (1, 8.25)):
        x = side * (x1 - 0.03)
        door = lambda z0, z1, half, d=0.0: [v((x - side * d, y + side * half, z0)), v((x - side * d, y - side * half, z0)),
                                           v((x - side * d, y - side * half, z1)), v((x - side * d, y + side * half, z1))]
        BUILT.face(door(0, 2.3, 1.0), fit("door"), Faces(0.8))
        LIT.face(door(2.45, 2.75, 0.42, 0.05), glow("exit"), use(GROUND))
    for x in (-8.0, 8.0):
        y = y0 + 0.03
        BUILT.face([v((x + 1, y, 0)), v((x - 1, y, 0)), v((x - 1, y, 2.3)), v((x + 1, y, 2.3))], fit("door"), Faces(0.8))
        LIT.face([v((x + 0.42, y + 0.05, 2.45)), v((x - 0.42, y + 0.05, 2.45)), v((x - 0.42, y + 0.05, 2.75)), v((x + 0.42, y + 0.05, 2.75))],
                 glow("exit"), use(GROUND))
    # Banners on the back wall, and two hung from a truss.
    y = y0 + 0.04
    for name, cx, z, w, h in (("banner_compo", 0.0, 4.0, 5.0, 5.0), ("banner_wide", -13.0, 4.0, 7.5, 2.5),
                              ("banner_tall_a", 13.0, 3.5, 2.2, 4.4), ("banner_tall_b", 16.2, 3.5, 2.2, 4.4)):
        BUILT.face([v((cx + w / 2, y, z)), v((cx - w / 2, y, z)), v((cx - w / 2, y, z + h)), v((cx + w / 2, y, z + h))], fit(name), Faces(0.8))
    y = P.FRAMES[5]
    for name, cx, w, h in (("banner_round", -10.5, 4.2, 4.2), ("banner_wide", 10.5, 6.6, 2.2)):
        z = P.CHORD - 0.5 - h
        front = [v((cx - w / 2, y - 0.2, z)), v((cx + w / 2, y - 0.2, z)), v((cx + w / 2, y - 0.2, z + h)), v((cx - w / 2, y - 0.2, z + h))]
        BUILT.face(front, fit(name), Faces(0.8))
        BUILT.face([front[1] + Y * 0.02, front[0] + Y * 0.02, front[3] + Y * 0.02, front[2] + Y * 0.02], crop("molton"), Faces(0.3))
        for dx in (-w / 2 + 0.1, w / 2 - 0.1):
            tube(BUILT, (cx + dx, y - 0.2, z + h), (cx + dx, y - 0.2, P.CHORD - 0.15), ring(0.012, 3), crop("steel"), Strip(0.3))


def lamp(name, at, to, color):
    """A can on a yoke, or a bar on the floor for the ones that shine up the walls."""
    at, to = Vector(at), Vector(to)
    d = (to - at).normalized()
    swatch = {P.TEAL: "teal", P.BLUE: "blue", P.RED: "red", P.AMBER: "amber", P.MAGENTA: "magenta", P.VIOLET: "violet"}[color]
    if name.startswith("Up"):
        fr = Fr((at.x, at.y, 0))
        box(GEAR, fr, -0.09, 0.09, -0.4, 0.4, 0, 0.2, crop("lamp"), use(GROUND, Vector((at.x, at.y, 0)), 0.3), "xXyY")
        LIT.face([fr(-0.07, -0.38, 0.2), fr(0.07, -0.38, 0.2), fr(0.07, 0.38, 0.2), fr(-0.07, 0.38, 0.2)], glow(swatch), use(GROUND))
        SPOTS.append((name, at + Z * 0.02, d))
        return
    back = at - d * 0.36
    body = tube(BUILT, back, at, ring(0.14, 6), crop("lamp"), Strip(0.6))
    s = Z.cross(d)
    s = s.normalized() if s.length > 1e-4 else X.copy()
    t = d.cross(s)
    LIT.face([at + (-s - t) * 0.12, at + (s - t) * 0.12, at + (s + t) * 0.12, at + (-s + t) * 0.12], glow(swatch), fixed(body, 0.3, 0.1))
    BUILT.face([back + (-s - t) * 0.1, back + (s - t) * 0.1, back + (s + t) * 0.1, back + (-s + t) * 0.1][::-1], crop("lamp"), fixed(body, 0.05, 0.1))
    mid = at - d * 0.18
    tube(BUILT, mid, Vector((mid.x, mid.y, mid.z + 0.42)), ring(0.02, 3), crop("lamp"), fixed(body, 0.18, 0.1))
    SPOTS.append((name, at + d * 0.03, d))


def stage():
    sx0, sx1, sy0, sy1, _, top = P.STAGE
    molton = crop("molton")
    box(BUILT, W, sx0, sx1, sy0, sy1, 0, top, {"Z": crop("steel"), "*": molton}, Faces(0.8), "xXyZ")
    dx0, dx1, dy = P.DRAPE
    BUILT.face([Vector((dx0, dy, 0)), Vector((dx1, dy, 0)), Vector((dx1, dy, EAVES)), Vector((dx0, dy, EAVES))], molton, Faces(0.4))
    for cx in (-4.0, 4.0):  # steps
        for i in range(5):
            box(BUILT, W, cx - 0.8, cx + 0.8, sy0 - 0.3 * (5 - i), sy0 - 0.3 * (4 - i), 0, top * (i + 1) / 6, crop("steel"), Faces(0.8), "xXyZ")
    for side, picture in ((-1, 40), (1, 46)):  # a small screen on a stand at each end, and the compo crew's desk
        cx, y = side * 10.6, sy0 + 0.6
        box(BUILT, W, cx - 0.95, cx + 0.95, y, y + 0.08, top + 1.2, top + 2.6, crop("case_black"), Faces(0.6), "xXyYZ")
        tube(BUILT, (cx, y + 0.12, top), (cx, y + 0.12, top + 1.9), ring(0.04, 4), crop("chair_legs"), Strip(0.6))
        LIT.face([Vector((cx - 0.9, y - 0.01, top + 1.25)), Vector((cx + 0.9, y - 0.01, top + 1.25)), Vector((cx + 0.9, y - 0.01, top + 2.55)),
                  Vector((cx - 0.9, y - 0.01, top + 2.55))], glow(f"picture_{picture}"), use(GROUND))
    desk = table(Fr((-7.6, sy0 + 1.6, top)), "table_grey", 1.5)
    for sx in (-0.6, 0.0, 0.6):
        setup(Fr((-7.6 + sx, sy0 + 2.0, top + P.TABLE[2]), math.pi), desk, False, False)
    ax, ay, az = P.ARRAYS
    grille = {"y": fit("grille"), "*": crop("case_black")}
    for side in (-1, 1):
        fr = Fr((side * ax, ay, az))
        for cx in (-0.4, 0.4):
            tube(BUILT, fr(cx, 0.28, 0), fr(cx, 0.28, P.CHORD - 0.15 - az), ring(0.015, 3), crop("steel"), Strip(0.3))
        for i in range(8):
            box(BUILT, fr, -0.6, 0.6, 0, 0.56, -0.38, 0, grille, Faces(0.6), "xXyYzZ" if i in (0, 7) else "xXyY")
            fr = fr.child((0, 0, -0.39), pitch=math.radians(1.5 + i * 0.9))
        for i in range(4):  # the subs under the stage's edge
            cx = side * (3.2 + i * 2.3)
            box(BUILT, W, cx - 0.65, cx + 0.65, sy0 - 1.0, sy0 - 0.05, 0, 0.62, grille, Faces(0.7), "xXyZ")
    y, z, half = P.RIG
    truss(BUILT, (-half, y, z), (half, y, z), 0.32, 0.5)
    for cx in (-half + 0.5, -half / 3, half / 3, half - 0.5):
        tube(BUILT, (cx, y, z + 0.16), (cx, y, P.CHORD - 0.15), ring(0.015, 3), crop("steel"), Strip(0.3))
    for name, at, to, _, color, _ in P.WASH:
        lamp(name, at, to, color)
    # The projector under the truss in front of the tower's.
    py = P.FRAMES[4]
    box(BUILT, W, -0.45, 0.45, py - 0.6, py + 0.6, 12.75, 13.2, crop("case_grey"), Faces(0.6))
    for cx, cy in ((-0.4, -0.5), (0.4, -0.5), (-0.4, 0.5), (0.4, 0.5)):
        tube(BUILT, (cx, py + cy, 13.2), (cx, py + cy, P.CHORD - 0.15), ring(0.015, 3), crop("steel"), Strip(0.3))
    LIT.face([Vector((0.14, py + 0.61, 12.84)), Vector((-0.14, py + 0.61, 12.84)), Vector((-0.14, py + 0.61, 13.1)), Vector((0.14, py + 0.61, 13.1))],
             glow("lens"), use(GROUND))


# ---------------------------------------------------------------- tables and what is on them

def table(fr, style, density, w=P.TABLE[0], d=P.TABLE[1], h=P.TABLE[2], own=False):
    """`fr` is on the floor under its middle. Gives the island of its top. `own` is the seat's, with its own picture."""
    top = Island(fr(0, 0, 0), fr.dir(1, 0, 0), fr.dir(0, 1, 0), density)
    box(TABLES, fr, -w / 2, w / 2, -d / 2, d / 2, h - 0.028, h, crop("bezel_black" if own else style), top, "xXyY" if own else "xXyYZ")
    if own:
        box(NEAREST, fr, -w / 2, w / 2, -d / 2, d / 2, h - 0.028, h, ("desk", "top"), top, "Z")
    for sx in (-1, 1):
        for sy in (-1, 1):
            x, y = sx * (w / 2 - 0.08), sy * (d / 2 - 0.07)
            tube(TABLES, fr(x, y, 0), fr(x, y, h - 0.028), ring(0.02, 3), crop("chair_legs"), top)
    return top


def chair(fr, style, detail, far):
    """`fr` is on the floor under the seat's middle; it faces +y."""
    lm = use(GROUND, fr(0, 0, 0), 0.25)
    box(CHAIRS, fr, -0.21, 0.21, -0.2, 0.22, 0.42, 0.455, crop(style), lm, "Z" if far else "xXyYZ")
    back = fr.child((0, -0.2, 0.455), pitch=math.radians(8))
    box(CHAIRS, back, -0.2, 0.2, -0.03, 0.0, 0.12, 0.42, crop(style), lm, "xXyYZ" if detail else "yY")
    legs = crop("chair_legs")
    for sx in (-1, 1):
        if detail:
            for sy in (-1, 1):
                tube(CHAIRS, fr(sx * 0.21, sy * 0.21, 0), fr(sx * 0.18, sy * 0.17, 0.42), ring(0.014, 3), legs, lm)
            tube(CHAIRS, fr(sx * 0.18, -0.2, 0.42), back(sx * 0.18, -0.015, 0.14), ring(0.014, 3), legs, lm)
        elif not far:  # both legs of a side as one sheet, seen from either side
            pts = [fr(sx * 0.2, -0.22, 0), fr(sx * 0.2, 0.22, 0), fr(sx * 0.19, 0.18, 0.42), fr(sx * 0.19, -0.18, 0.42)]
            CHAIRS.face(pts, legs, lm)
            CHAIRS.face(pts[::-1], legs, lm)


def screen(fr, pts, picture):
    name = "off" if picture is None else f"picture_{picture}"
    LIT.face([fr(*p) for p in pts], glow(name), use(GROUND))


def crt(fr, lm, cx, yf, w, style, picture, detail, z0=0.035):
    h, d = w * 0.92, w * 1.0
    f = [(cx - w / 2, yf, z0), (cx + w / 2, yf, z0), (cx + w / 2, yf, z0 + h), (cx - w / 2, yf, z0 + h)]
    k, r = 0.72, 0.8
    b = [(cx - w * k / 2, yf + d, z0 + 0.02), (cx + w * k / 2, yf + d, z0 + 0.02), (cx + w * k / 2, yf + d, z0 + h * r), (cx - w * k / 2, yf + d, z0 + h * r)]
    q = lambda *c: [fr(*p) for p in c]
    side = crop(style)
    GEAR.face(q(*f), crop(style if style != "case_black" else "bezel_black"), lm)
    GEAR.face(q(f[3], f[2], b[2], b[3]), side, lm)
    GEAR.face(q(f[1], b[1], b[2], f[2]), side, lm)
    GEAR.face(q(b[0], f[0], f[3], b[3]), side, lm)
    GEAR.face(q(b[1], b[0], b[3], b[2]), fit("crt_back") if style == "case_beige" else side, lm)
    if detail:
        box(GEAR, fr, cx - w * 0.3, cx + w * 0.3, yf + 0.04, yf + d * 0.7, z0 - 0.035, z0, side, lm, "xXyY")
    sw, sh, zc = w * 0.80, h * 0.70, z0 + h * 0.55
    screen(fr, [(cx - sw / 2, yf - 0.004, zc - sh / 2), (cx + sw / 2, yf - 0.004, zc - sh / 2), (cx + sw / 2, yf - 0.004, zc + sh / 2),
                (cx - sw / 2, yf - 0.004, zc + sh / 2)], picture)


def lcd(fr, lm, cx, yf, w, picture, detail):
    h, z0, t = w * 0.6, 0.11, 0.035
    style = rnd.choice(("case_black", "case_black", "case_grey", "case_white"))
    box(GEAR, fr, cx - w / 2, cx + w / 2, yf, yf + t, z0, z0 + h, {"y": crop("bezel_black"), "*": crop(style)}, lm, "xXyYZ" if detail else "yYZ")
    tube(GEAR, fr(cx, yf + t + 0.02, 0), fr(cx, yf + t + 0.02, z0 + h * 0.5), bar(0.06, 0.03), crop(style), lm, up=fr.dir(0, 1, 0))
    if detail:
        box(GEAR, fr, cx - 0.12, cx + 0.12, yf - 0.04, yf + 0.14, 0, 0.012, crop(style), lm, "xXyYZ")
    sw, sh = w - 0.03, h - 0.035
    zc = z0 + h / 2 + 0.004
    screen(fr, [(cx - sw / 2, yf - 0.003, zc - sh / 2), (cx + sw / 2, yf - 0.003, zc - sh / 2), (cx + sw / 2, yf - 0.003, zc + sh / 2),
                (cx - sw / 2, yf - 0.003, zc + sh / 2)], picture)


def laptop(fr, lm, cx, yf, picture, detail):
    style, deck = rnd.choice((("case_black", "deck_black"), ("case_grey", "deck_silver"), ("case_black", "deck_black")))
    w, d = 0.34, 0.235
    fr = fr.child((cx, yf, 0), yaw=math.radians(rnd.uniform(-12, 12)))
    box(GEAR, fr, -w / 2, w / 2, 0, d, 0, 0.018, {"Z": fit(deck), "*": crop(style)}, lm, "xXyZ" if detail else "Z")
    lid = fr.child((0, d, 0.018), pitch=math.radians(-rnd.uniform(12, 28)))
    box(GEAR, lid, -w / 2, w / 2, 0, 0.008, 0, 0.225, {"y": crop("bezel_black"), "*": crop(style)}, lm, "yY")
    screen(lid, [(-w / 2 + 0.012, -0.002, 0.014), (w / 2 - 0.012, -0.002, 0.014), (w / 2 - 0.012, -0.002, 0.212), (-w / 2 + 0.012, -0.002, 0.212)], picture)


def pc(fr, lm, cx, yc, detail):
    style = rnd.choice(("beige", "black", "black", "grey", "glass"))
    case = {"beige": "case_beige", "black": "case_black", "grey": "case_grey", "glass": "case_black"}[style]
    w, d, h = 0.19, 0.42, 0.42
    box(GEAR, fr, cx - w / 2, cx + w / 2, yc - d / 2, yc + d / 2, 0, h, {"y": fit("tower_" + style), "*": crop(case)}, lm, "xXyYZ")
    if style in ("black", "glass") and rnd.random() < 0.7:
        led = rnd.choice(("rainbow", "teal", "magenta", "green", "red", "blue", "violet"))
        y = yc - d / 2 - 0.003
        if style == "glass":
            pts = [(cx - 0.07, y, 0.04), (cx + 0.07, y, 0.04), (cx + 0.07, y, 0.38), (cx - 0.07, y, 0.38)]
        else:
            pts = [(cx - 0.085, y, 0.03), (cx - 0.07, y, 0.03), (cx - 0.07, y, 0.39), (cx - 0.085, y, 0.39)]
        LIT.face([fr(*p) for p in pts], glow(led), use(GROUND))


def keyboard(fr, lm, cx, yc, style, detail, w=0.44, d=0.15, h=0.022):
    fr = fr.child((cx, yc, 0), yaw=math.radians(rnd.uniform(-9, 9)))
    side = {"keys_beige": "case_beige", "keys_black": "case_black", "c64": "case_beige"}[style]
    box(GEAR, fr, -w / 2, w / 2, -d / 2, d / 2, 0, h, {"Z": fit(style), "*": crop(side)}, lm, "xXyYZ" if detail else "Z")


def can(fr, lm, cx, cy):
    tube(GEAR, fr(cx, cy, 0), fr(cx, cy, 0.12), ring(0.033, 6), fit("can"), lm)
    GEAR.face([fr(cx - 0.03, cy - 0.03, 0.12), fr(cx + 0.03, cy - 0.03, 0.12), fr(cx + 0.03, cy + 0.03, 0.12), fr(cx - 0.03, cy + 0.03, 0.12)],
              crop("chair_legs"), lm)


def setup(fr, top, detail, far):
    """What one seat has on the table, 60 cm of it. `fr` is on the top at the middle of the seat's edge, the
    table to +y. Says what it was."""
    lm = use(top, fr(0, 0.45, 0), 0.1)
    kind = rnd.choices(("crt", "lcd", "laptop", "c64", "none"), (24, 30, 24, 12, 10))[0]
    on = lambda pictures: None if rnd.random() < 0.06 else rnd.choice(pictures)
    side = rnd.choice((-1, 1))
    if kind == "crt":
        style = rnd.choice(("case_beige", "case_beige", "case_black", "case_grey"))
        w, z = rnd.uniform(0.34, 0.4), 0.035
        if rnd.random() < 0.5:  # on its computer
            z += 0.11
            box(GEAR, fr, -0.21, 0.21, 0.34, 0.76, 0, 0.11, {"y": fit("tower_beige" if style == "case_beige" else "tower_grey"), "*": crop(style)}, lm,
                "xXyYZ" if detail else "xXy")
        crt(fr, lm, 0.0, 0.36, w, style, on(S.RETRO + S.DEMOS + S.MODERN[:8]), detail, z)
        if not far:
            keyboard(fr, lm, 0.0, 0.17, "keys_beige" if style == "case_beige" else "keys_black", detail)
    elif kind == "lcd":
        tower = rnd.random() < 0.4
        lcd(fr, lm, -side * 0.07 if tower else 0.0, 0.5, rnd.uniform(0.4, 0.45) if tower else rnd.uniform(0.44, 0.5), on(S.MODERN + S.DEMOS), detail)
        if tower:
            pc(fr, lm, side * 0.26, 0.52, detail)
        if not far:
            keyboard(fr, lm, -side * 0.05, 0.2, "keys_black", detail)
    elif kind == "laptop":
        laptop(fr, lm, rnd.uniform(-0.1, 0.1), rnd.uniform(0.16, 0.34), on(S.MODERN + S.DEMOS), detail)
    elif kind == "c64":
        crt(fr, lm, -side * 0.06, 0.42, rnd.uniform(0.33, 0.36), rnd.choice(("case_beige", "case_grey")), on(S.RETRO + S.DEMOS), detail)
        keyboard(fr, lm, -side * 0.06, 0.2, "c64", not far, 0.40, 0.2, 0.06)
        if detail:  # and its disk drive
            box(GEAR, fr, side * 0.27 - 0.09, side * 0.27 + 0.09, 0.3, 0.65, 0, 0.09, crop("case_beige"), lm, "xXyYZ")
    if detail and kind != "none":
        for _ in range(rnd.randint(0, 2)):
            can(fr, lm, rnd.uniform(-0.28, 0.28), rnd.uniform(0.03, 0.12))
    return kind


def rows():
    w, d, h = P.TABLE
    seat = Vector(P.SEAT[:2])
    chairs = ("chair_black", "chair_black", "chair_black", "chair_blue", "chair_red")
    count = seats = 0
    for y in P.PAIRS:
        for left, n in P.BLOCKS:
            if left == P.BLOCKS[2][0] and any(abs(y - no) < 0.01 for no in P.NO_MIDDLE):
                continue
            style = rnd.choice(("table_white", "table_white", "table_grey", "table_wood", "table_birch"))
            for i in range(n):
                cx = left + w * (i + 0.5)
                for back in (0, 1):  # the table whose seats look at the big screen, then the one behind it
                    cy = y + d * (back + 0.5)
                    dist = (Vector((cx, cy)) - seat).length
                    detail, far = dist < P.NEAR, dist > 2 * P.NEAR
                    top = table(Fr((cx, cy, 0)), style, 3.0 if detail else 1.5)
                    if not back and abs(cx - P.FLOOR_SEAT[0]) < 0.01 and abs(y - P.FLOOR_SEAT[1] - 0.48) < 0.01:
                        count += 1
                        continue
                    turn = math.pi * back
                    for sx in (-0.6, 0.0, 0.6):
                        edge = cy + (d / 2 if back else -d / 2)
                        if setup(Fr((cx + sx, edge, h), turn), top, detail, far) == "none" and rnd.random() < 0.7:
                            continue
                        seats += 1
                        out = rnd.uniform(0.28, 0.6)
                        at = (cx + sx + rnd.uniform(-0.05, 0.05), edge + (out if back else -out), 0)
                        chair(Fr(at, turn + math.radians(rnd.gauss(0, 16))), rnd.choice(chairs), detail, far)
                    if rnd.random() < 0.07:  # a rope of lights along the middle of a pair
                        fr = Fr((cx, y + d, h))
                        box(LIT, fr, -w / 2 + 0.05, w / 2 - 0.05, -0.012, 0.012, 0, 0.02, glow(rnd.choice(("rainbow", "rainbow", "warm", "magenta", "teal"))),
                            use(GROUND), "yYZ")
                    count += 1
    print("tables on the floor:", count, "seats taken:", seats)
    # Cable ramps across the aisles.
    for x in (-5.25, 5.25, -13.9, 13.9):
        for y in P.PAIRS[1::3]:
            fr = Fr((x, y + 2 * d + 0.9, 0))
            half = 0.75 if abs(x) < 6 else 0.7
            box(GEAR, fr, -half, half, -0.16, 0.16, 0, 0.045, {"Z": fit("ramp"), "*": crop("case_black")}, use(GROUND, fr(0, 0, 0), 0.3), "yYZ")


def tower():
    tx0, tx1, ty0, ty1, h = P.TOWER
    molton, black = crop("molton"), crop("case_black")
    box(BUILT, W, tx0, tx1, ty0, ty1, 0, h, molton, Faces(1.0), "xXyY")
    deck = box(NEAREST, W, tx0, tx1, ty0, ty1, 0, h, ("desk", "deck"), Faces(2.5), "Z")["Z"]
    BUILT.face(banner_pts(ty1 + 0.02), fit("banner_orga"), Faces(1.0))
    # The board along the front, up to just under the tables' tops.
    box(BUILT, W, tx0, tx1, ty1 - 0.04, ty1, h, h + P.TABLE[2] - 0.02, black, Faces(1.5), "xXyYZ")
    rail = use(deck)
    pipe = crop("chair_legs")

    def railing(a, b):
        a, b = Vector(a), Vector(b)
        n = max(1, round((b - a).length / 1.4))
        for i in range(n + 1):
            p = a + (b - a) * i / n
            tube(GEAR, p, p + Z * 1.0, ring(0.022, 4), pipe, rail)
        for z in (0.5, 1.0):
            tube(GEAR, a + Z * z, b + Z * z, ring(0.02, 4), pipe, rail)

    lx0, lx1, ly0, ly1, steps = P.STAIRS
    e = 0.04
    railing((tx0 + e, ty1 - 0.1, h), (tx0 + e, ty0 + e, h))
    railing((tx0 + e, ty0 + e, h), (tx1 - e, ty0 + e, h))
    railing((tx1 - e, ty0 + e, h), (tx1 - e, ly0 - 0.3, h))
    railing((tx1 - e, ly1, h), (tx1 - e, ty1 - 0.1, h))
    # The landing and the steps down beside it.
    stairs = Island(density=2.0)
    wood = crop("plywood")
    box(BUILT, W, lx0, lx1, ly0, ly1, h - 0.06, h, wood, stairs, "xXyYZ")
    rise, run = h / (steps + 1), 0.27
    for i in range(1, steps + 1):
        box(BUILT, W, lx0 + 0.02, lx1 - 0.02, ly0 - i * run, ly0 - (i - 1) * run, h - i * rise - 0.04, h - i * rise, wood, stairs, "xXyZ")
    foot = (ly0 - steps * run - run * 0.5, 0.0)
    for x in (lx0 + 0.04, lx1 - 0.04):
        tube(BUILT, (x, ly0, h - 0.12), (x, foot[0], rise - 0.12), bar(0.05, 0.2), crop("steel"), Strip(1.0))
    for x, y in ((lx1 - 0.05, ly0 + 0.05), (lx1 - 0.05, ly1 - 0.05)):
        tube(BUILT, (x, y, 0), (x, y, h - 0.06), ring(0.03, 4), pipe, Strip(1.0))
    rail = use(stairs)
    railing((lx1 - e, ly0, h), (lx1 - e, ly1 - e, h))
    railing((lx1 - e, ly1 - e, h), (lx0 + 0.1, ly1 - e, h))
    for z in (0.5, 1.0):
        tube(GEAR, (lx1 - e, ly0, h + z), (lx1 - e, foot[0] + run, rise + z), ring(0.02, 4), pipe, rail)
    tube(GEAR, (lx1 - e, foot[0] + run, rise), (lx1 - e, foot[0] + run, rise + 1.0), ring(0.022, 4), pipe, rail)

    # The seat's table, left bare for what the user puts there, and one on each side for the crew.
    dx0, dx1, dy0, dy1, top = P.DESK
    table(Fr(((dx0 + dx1) / 2, (dy0 + dy1) / 2, h)), "table_grey", 8.0, dx1 - dx0, dy1 - dy0, own=True)
    for side in (-1, 1):
        cx = side * 2.35
        isl = table(Fr((cx, (dy0 + dy1) / 2, h)), "table_grey", 6.0)
        fr = Fr((cx, dy0, top))
        lm = use(isl, fr(0, 0.4, 0), 0.1)
        if side < 0:  # light and sound
            desk = fr.child((-0.28, 0.08, 0), pitch=math.radians(9))
            box(GEAR, desk, -0.5, 0.5, 0, 0.55, 0, 0.09, {"Z": fit("mixer"), "*": black}, lm, "xXyYZ")
            lcd(fr, lm, 0.52, 0.5, 0.5, 27, True)
            # A lamp on a neck over the faders.
            tube(GEAR, fr(-0.75, 0.7, 0), fr(-0.6, 0.45, 0.42), ring(0.008, 3), black, lm)
            box(GEAR, fr, -0.68, -0.52, 0.41, 0.45, 0.4, 0.43, black, lm, "xXyYZ")
            LIT.face([fr(-0.67, 0.445, 0.399), fr(-0.53, 0.445, 0.399), fr(-0.53, 0.415, 0.399), fr(-0.67, 0.415, 0.399)], glow("warm"), use(GROUND))
        else:  # the pictures for the big screen
            crt(fr, lm, -0.55, 0.36, 0.36, "case_grey", 40, True)
            crt(fr, lm, -0.14, 0.36, 0.36, "case_grey", 14, True)
            lcd(fr, lm, 0.48, 0.52, 0.52, 34, True)
            box(GEAR, fr, -0.6, 0.0, 0.05, 0.3, 0, 0.07, {"Z": fit("mixer"), "*": black}, lm, "xXyYZ")
            keyboard(fr, lm, 0.48, 0.2, "keys_black", True)
    case = {"Z": fit("flightcase"), "x": fit("flightcase"), "X": fit("flightcase"), "y": fit("flightcase"), "Y": fit("flightcase")}
    box(BUILT, W, tx0 + 0.3, tx0 + 1.5, ty0 + 0.3, ty0 + 0.9, h, h + 0.62, case, Faces(2.0), "xXyYZ")
    box(BUILT, W, tx0 + 1.7, tx0 + 2.5, ty0 + 0.3, ty0 + 0.9, h, h + 0.5, case, Faces(2.0), "xXyYZ")
    box(BUILT, W, tx0 - 1.4, tx0 - 0.2, ty0 + 0.4, ty0 + 1.0, 0, 0.62, case, Faces(1.0), "xXyYZ")


def banner_pts(y):
    return [Vector((-2.7, y, 0.35)), Vector((2.7, y, 0.35)), Vector((2.7, y, 1.55)), Vector((-2.7, y, 1.55))]


hall()
stage()
rows()
tower()


# ---------------------------------------------------------------- the lightmap's layout

def lay_out():
    """Put the islands on shelves, as large as fits."""
    def sizes(scale):
        out = []
        for isl in ISLANDS:
            w, h = (max(MIN_TEXELS, math.ceil((isl.hi[i] - isl.lo[i]) * isl.density * scale)) for i in (0, 1))
            out.append((isl, max(w, h), min(w, h), h > w))
        return sorted(out, key=lambda s: -s[2])

    def place(scale, keep=False):
        """Tallest first, in shelves; beside a tall one the lower ones are stacked in columns."""
        y = shelf = 0
        x = SIZE
        columns = []  # x, width, the next free y
        for isl, w, h, turned in sizes(scale):
            w, h = w + 2 * PAD, h + 2 * PAD
            column = next((c for c in columns if w <= c[1] and c[2] + h <= y + shelf), None)
            if column is None:
                if x + w > SIZE:
                    x, y, shelf, columns = 0, y + shelf, h, []
                column = [x, w, y]
                columns.append(column)
                x += w
            if keep:
                isl.rect, isl.turned = (column[0] + PAD, column[2] + PAD, w - 2 * PAD, h - 2 * PAD), turned
            column[2] += h
        return y + shelf <= SIZE

    low, high = 0.5, 400.0
    for _ in range(40):
        mid = (low + high) / 2
        low, high = (mid, high) if place(mid) else (low, mid)
    place(low, True)
    return low


def lightmap_uv(isl, u, v):
    """Where a point of an island is in the map, at least half a texel inside it."""
    x, y, w, h = isl.rect
    f = [(c - lo) / (hi - lo) if hi - lo > 1e-9 else 0.5 for c, lo, hi in zip((u, v), isl.lo, isl.hi)]
    if isl.turned:
        f = f[::-1]
    return (x + min(max(f[0] * w, 0.5), w - 0.5)) / SIZE, (y + min(max(f[1] * h, 0.5), h - 0.5)) / SIZE


for isl in [i for i in ISLANDS if i.lo[0] > i.hi[0]]:
    ISLANDS.remove(isl)
for i, isl in enumerate(ISLANDS):
    isl.id = i + 1
TEXELS = lay_out()
print(f"lightmap: {len(ISLANDS)} islands, {TEXELS:.1f} texels a metre where the density is 1")


# ---------------------------------------------------------------- the scene

bpy.ops.wm.read_factory_settings(use_empty=True)
sc = bpy.context.scene
TEX = os.path.join(HERE, "textures")


def collection(name):
    c = bpy.data.collections.new(name)
    sc.collection.children.link(c)
    return c


def image(name, space):
    img = bpy.data.images.load(os.path.join(TEX, name))
    img.colorspace_settings.name = space
    return img


def material(name):
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    nt = mat.node_tree
    b = nt.nodes["Principled BSDF"]
    uv = nt.nodes.new("ShaderNodeUVMap")
    uv.uv_map = "UVMap"

    def tex(file, space):
        n = nt.nodes.new("ShaderNodeTexImage")
        n.image = image(file, space)
        nt.links.new(uv.outputs[0], n.inputs[0])
        return n

    col = tex(f"party_{name}_basecolor.png", "sRGB")
    nt.links.new(col.outputs[0], b.inputs["Base Color"])
    if name == "glow":
        nt.links.new(col.outputs[0], b.inputs["Emission Color"])
        b.inputs["Emission Strength"].default_value = GLOW
        b.inputs["Roughness"].default_value = 0.3
        return mat
    orm, nrm = tex(f"party_{name}_orm.png", "Non-Color"), tex(f"party_{name}_normal.png", "Non-Color")
    sep = nt.nodes.new("ShaderNodeSeparateColor")
    nt.links.new(orm.outputs[0], sep.inputs[0])
    nt.links.new(sep.outputs["Green"], b.inputs["Roughness"])
    nt.links.new(sep.outputs["Blue"], b.inputs["Metallic"])
    nm = nt.nodes.new("ShaderNodeNormalMap")
    nm.uv_map = "UVMap"
    nt.links.new(nrm.outputs[0], nm.inputs["Color"])
    nt.links.new(nm.outputs[0], b.inputs["Normal"])
    grp = bpy.data.node_groups.get("glTF Material Output") or bpy.data.node_groups.new("glTF Material Output", "ShaderNodeTree")
    if not grp.interface.items_tree:
        grp.interface.new_socket("Occlusion", in_out="INPUT", socket_type="NodeSocketFloat")
    g = nt.nodes.new("ShaderNodeGroup")
    g.node_tree = grp
    nt.links.new(sep.outputs["Red"], g.inputs["Occlusion"])
    return mat


hall_c, props, lights = collection("Hall"), collection("Props"), collection("Lights")
def load(path, at, coll):
    full = os.path.join(ROOT, path)
    if not os.path.exists(full):
        print("MISSING", path)
        return []
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=full, merge_vertices=True)
    new = [o for o in bpy.data.objects if o not in before]
    for o in new:
        for c in o.users_collection:
            c.objects.unlink(o)
        coll.objects.link(o)
        if o.parent is None:
            o.matrix_world = Matrix.Translation(at) @ o.matrix_world
    return new


load("bigscreen/bigscreen.glb", P.SCREEN[0], props)
load("c64/c64.glb", P.C64, props)
# Before the materials: the importer wants its own "glTF Material Output".
MATS = {name: material(name) for name in ("floor", "brick", "roof", "gear", "desk", "glow")}
OBJECTS = {}
total = 0
for part in PARTS:
    n = len(part.pts)
    me = bpy.data.meshes.new(part.name)
    me.vertices.add(n)
    me.vertices.foreach_set("co", np.array([tuple(p) for p in part.pts], np.float32).ravel())
    me.loops.add(n)
    me.loops.foreach_set("vertex_index", np.arange(n, dtype=np.int32))
    me.polygons.add(n // 3)
    me.polygons.foreach_set("loop_start", np.arange(0, n, 3, dtype=np.int32))
    me.polygons.foreach_set("loop_total", np.full(n // 3, 3, np.int32))
    me.update(calc_edges=True)
    me.validate()
    assert len(me.polygons) == n // 3, (part.name, len(me.polygons), n // 3)
    me.uv_layers.new(name="UVMap").data.foreach_set("uv", np.array(part.uv0, np.float32).ravel())
    part.uv1 = np.array([lightmap_uv(*l) for l in part.lm], np.float32)
    me.uv_layers.new(name="Lightmap").data.foreach_set("uv", part.uv1.ravel())
    me.uv_layers["UVMap"].active = me.uv_layers["UVMap"].active_render = True
    me.materials.append(MATS[part.material])
    o = bpy.data.objects.new(part.name, me)
    hall_c.objects.link(o)
    OBJECTS[part.name] = o
    total += n // 3
    print(f"{part.name}: {n // 3} triangles")
print("triangles", total)


big = bpy.data.objects.get("Screen")
if big:
    mat = bpy.data.materials.new("screen_on")
    mat.use_nodes = True
    nt = mat.node_tree
    b = nt.nodes["Principled BSDF"]
    t = nt.nodes.new("ShaderNodeTexImage")
    t.image = image("big_picture.png", "sRGB")
    b.inputs["Base Color"].default_value = (0, 0, 0, 1)
    nt.links.new(t.outputs[0], b.inputs["Emission Color"])
    b.inputs["Emission Strength"].default_value = 5.0
    big.data.materials.clear()
    big.data.materials.append(mat)

spots = []
at = {name: (p, d) for name, p, d in SPOTS}
for name, _, _, watts, color, cone in P.WASH:
    d = bpy.data.lights.new("Light_" + name, "SPOT")
    d.energy, d.color, d.spot_size, d.spot_blend, d.shadow_soft_size = watts, color, math.radians(cone), 0.5, 0.08
    o = bpy.data.objects.new("Light_" + name, d)
    lights.objects.link(o)
    o.location = at[name][0]
    o.rotation_euler = at[name][1].to_track_quat("-Z", "Y").to_euler()
    spots.append(o)

# The big screen all white, for the light it throws: only there while that is baked.
bw, bh = P.SCREEN[1][0] / 2, P.SCREEN[1][1] / 2
me = bpy.data.meshes.new("Big_White")
me.from_pydata([(-bw, 0, -bh), (bw, 0, -bh), (bw, 0, bh), (-bw, 0, bh)], [], [(0, 1, 2, 3)])
mat = bpy.data.materials.new("big_white")
mat.use_nodes = True
mat.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0, 0, 0, 1)
mat.node_tree.nodes["Principled BSDF"].inputs["Emission Color"].default_value = (1, 1, 1, 1)
mat.node_tree.nodes["Principled BSDF"].inputs["Emission Strength"].default_value = 1.0
me.materials.append(mat)
white = bpy.data.objects.new("Big_White", me)
lights.objects.link(white)
white.location = Vector(P.SCREEN[0]) - Y * 0.01
white.hide_render = white.hide_viewport = True

w = bpy.data.worlds.new("night")
w.use_nodes = True
w.node_tree.nodes["Background"].inputs[0].default_value = (0, 0, 0, 1)
sc.world = w

cd = bpy.data.cameras.new("Seat")
cd.lens, cd.clip_start, cd.clip_end = 16, 0.02, 200
cam = bpy.data.objects.new("Seat", cd)
lights.objects.link(cam)
cam.location = P.SEAT
cam.rotation_euler = ((Vector(P.SCREEN[0]) - Vector((0, 0, 1.5))) - Vector(P.SEAT)).to_track_quat("-Z", "Y").to_euler()
sc.camera = cam
sc.render.engine = "CYCLES"
sc.cycles.samples = SAMPLES
sc.cycles.use_denoising = True
sc.view_settings.view_transform = "AgX"


# ---------------------------------------------------------------- the light, baked

AROUND = ((1, 0), (-1, 0), (1, 1), (-1, 1))


def island_map():
    """Each texel's island, counted from 1, and whether that one is thin."""
    ids = np.zeros((SIZE, SIZE), np.int32)
    for part in PARTS:
        if not part.baked:
            continue
        uv = part.uv1.astype(np.float64) * SIZE
        for i in range(0, len(uv), 3):
            a, b, c = uv[i], uv[i + 1], uv[i + 2]
            d = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1])
            if abs(d) < 1e-9:
                continue
            lo = np.floor(np.minimum(np.minimum(a, b), c)).astype(int).clip(0, SIZE - 1)
            hi = np.ceil(np.maximum(np.maximum(a, b), c)).astype(int).clip(1, SIZE)
            xs, ys = np.meshgrid(np.arange(lo[0], hi[0]) + 0.5, np.arange(lo[1], hi[1]) + 0.5)
            u = ((b[1] - c[1]) * (xs - c[0]) + (c[0] - b[0]) * (ys - c[1])) / d
            v = ((c[1] - a[1]) * (xs - c[0]) + (a[0] - c[0]) * (ys - c[1])) / d
            ids[lo[1]:hi[1], lo[0]:hi[0]][(u >= -1e-6) & (v >= -1e-6) & (u + v <= 1 + 1e-6)] = part.lm[i][0].id
    core = ids > 0
    for _ in range(THIN):
        core = core & np.all([np.roll(core, s, a) & (np.roll(ids, s, a) == ids) for s, a in AROUND], 0)
    thick = np.zeros(len(ISLANDS) + 2, bool)
    thick[ids[core]] = True
    print("texels used", round(float((ids > 0).mean()), 3), "in thin islands", round(float(((ids > 0) & ~thick[ids]).mean()), 3))
    return ids, (ids > 0) & ~thick[ids]


def denoise(img):
    raw = os.path.join(bpy.app.tempdir, img.name + ".exr")
    img.filepath_raw, img.file_format = raw, "OPEN_EXR"
    img.save()
    g = bpy.data.node_groups.new("denoise", "CompositorNodeTree")
    g.interface.new_socket("Image", in_out="OUTPUT", socket_type="NodeSocketColor")
    i, d, o = (g.nodes.new(t) for t in ("CompositorNodeImage", "CompositorNodeDenoise", "NodeGroupOutput"))
    i.image = img
    g.links.new(i.outputs[0], d.inputs[0])
    g.links.new(d.outputs[0], o.inputs[0])
    sc.compositing_node_group = g
    r = sc.render
    r.resolution_x = r.resolution_y = SIZE
    r.resolution_percentage = 100
    r.image_settings.file_format = "OPEN_EXR"
    r.filepath = raw[:-4] + "_dn.exr"
    bpy.ops.render.render(write_still=True)
    sc.compositing_node_group = None
    r.image_settings.file_format = "PNG"
    r.image_settings.color_depth = "8"
    out = bpy.data.images.load(r.filepath)
    out.colorspace_settings.name = "Linear Rec.709"
    return out


def smooth(light):
    """Even out the thin islands, each by itself: they are too small for the denoiser."""
    same = [(np.roll(ISLAND, s, a) == ISLAND)[..., None] for s, a in AROUND]
    for _ in range(SMOOTH):
        near = sum(np.roll(light, s, a) * k for (s, a), k in zip(AROUND, same))
        light = np.where(IS_THIN[..., None], (light + near) / (1 + sum(same)), light)
    return light


def fill(light, grow=0):
    """Give the texels between the islands the light of those nearest, as `room/build_room.py` does."""
    weight = (ISLAND > 0).astype(np.float32)[..., None]
    light, levels = light * weight, []
    for _ in range(grow):
        near, count = (sum(np.roll(a, s, axis) for s, axis in AROUND) for a in (light, weight))
        light = np.where(weight > 0, light, near / np.maximum(count, 1))
        weight = np.maximum(weight, np.minimum(count, 1))
    while len(light) > 1:
        levels.append((light, weight))
        n = len(light) // 2
        light, weight = (a.reshape(n, 2, n, 2, -1).sum((1, 3)) for a in (light, weight))
        light, weight = light / np.maximum(weight, 1), np.minimum(weight, 1)
    for own, weight in reversed(levels):
        light = np.where(weight > 0, own, light.repeat(2, 0).repeat(2, 1))
    return light


def bake(name, on, off):
    img = bpy.data.images.new(name, SIZE, SIZE, float_buffer=True, alpha=False)
    targets = [OBJECTS[p.name] for p in PARTS if p.baked]
    nodes = []
    for mat in {o.data.materials[0] for o in targets}:
        n = mat.node_tree.nodes.new("ShaderNodeTexImage")
        n.image = img
        mat.node_tree.nodes.active = n
        nodes.append((mat, n))
    for o in on:
        o.hide_render = False
    for o in off:
        o.hide_render = True
    bpy.ops.object.select_all(action="DESELECT")
    for o in targets:
        o.data.uv_layers.active = o.data.uv_layers["Lightmap"]
        o.select_set(True)
    bpy.context.view_layer.objects.active = targets[0]
    b = sc.render.bake
    b.use_pass_direct = b.use_pass_indirect = True
    b.use_pass_color = False
    b.margin, b.use_clear = 4, True
    bpy.ops.object.bake(type="DIFFUSE")
    for mat, n in nodes:
        mat.node_tree.nodes.remove(n)
    for o in targets:
        o.data.uv_layers.active = o.data.uv_layers["UVMap"]
    px = np.empty(SIZE * SIZE * 4, np.float32)
    img.pixels.foreach_get(px)
    px = px.reshape(SIZE, SIZE, 4)
    px[..., :3] = fill(px[..., :3])
    img.pixels.foreach_set(px.ravel())
    img = denoise(img)
    img.pixels.foreach_get(px.ravel())
    px[..., :3] = fill(smooth(px[..., :3]), 2)
    px = px.reshape(-1, 4)
    print(name, "light: max", px[:, :3].max(), "99.9%", np.percentile(px[:, :3], 99.9), "mean", px[:, :3].mean())
    v = np.clip(px[:, :3] / LIGHT_MAX, 0, 1)
    px[:, :3] = np.where(v < 0.0031308, v * 12.92, 1.055 * v ** (1 / 2.4) - 0.055)
    px[:, 3] = 1
    out = bpy.data.images.new(name + "_png", SIZE, SIZE, alpha=False)
    out.colorspace_settings.name = "sRGB"
    out.pixels.foreach_set(px.ravel())
    out.filepath_raw = os.path.join(TEX, name + ".png")
    out.file_format = "PNG"
    out.save()


if "nobake" not in OPTS:
    ISLAND, IS_THIN = island_map()
    shining, there = [OBJECTS["Glow"]], list(props.all_objects)
    if ONLY in ("", "wash"):
        bake("party_light_wash", spots, shining + there)
    if ONLY in ("", "screens"):
        bake("party_light_screens", shining, spots + there)
    if ONLY in ("", "big"):
        bake("party_light_big", [white], spots + shining + there)
    for o in spots + shining + there:
        o.hide_render = False
    white.hide_render = True

bpy.ops.object.select_all(action="DESELECT")
for o in hall_c.all_objects:
    o.select_set(True)
bpy.ops.export_scene.gltf(filepath=os.path.join(HERE, "party.glb"), use_selection=True, export_apply=True, export_tangents=True)
bpy.ops.wm.save_as_mainfile(filepath=os.path.join(HERE, "party.blend"))
