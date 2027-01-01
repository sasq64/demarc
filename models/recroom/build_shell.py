"""Build the rec room's shell: blender -b -t 5 --python-exit-code 1 -P build_shell.py
The textures must be there first (shell_textures.py); build_shell.sh does both."""

import math
import os
import sys

import bmesh
import bpy
from mathutils import Matrix, Vector, geometry

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import plan as P
import shell_layout as L

UP = Vector((0, 0, 1))
X0, X1, Y0, Y1, Z1 = L.X0, L.X1, L.Y0, L.Y1, L.Z1
# origin, direction to the right as seen from inside, length, where its panelling starts
WALLS = {
    "west": (Vector((X0, Y0, 0)), Vector((0, 1, 0)), Y1 - Y0, 0.0),
    "north": (Vector((X0, Y1, 0)), Vector((1, 0, 0)), X1 - X0, 5.2),
    "east": (Vector((X1, Y1, 0)), Vector((0, -1, 0)), Y1 - Y0, 12.8),
    "south": (Vector((X1, Y0, 0)), Vector((-1, 0, 0)), X1 - X0, 18.0),
    "side": (Vector((X1, L.SIDE_Y, 0)), Vector((-1, 0, 0)), X1 - L.SX0, 0.7),  # under the stair
    "shaft_n": (Vector((X1, L.SY1, 0)), Vector((1, 0, 0)), 0, 3.1),  # faces south; a runs back from X1
    "shaft_w": (Vector((P.STAIR_WALL_X, L.SY0, 0)), Vector((0, 1, 0)), L.SY1 - L.SY0, 9.3),  # faces east
}
COS = 1 / math.hypot(1, L.SLOPE)


def W(wall, a, z, d=0.0):
    o, al = WALLS[wall][:2]
    return o + al * a + al.cross(UP) * d + UP * z


def panel_uv(wall, a, z):
    return ((WALLS[wall][3] + a) / L.PANEL_TILE, z / L.PANEL_TILE)


def region(name, fx, fy):
    x, y, w, h = L.REGIONS[name]
    return ((x + fx * w) / L.ATLAS, 1 - (y + fy * h) / L.ATLAS)


def strip_uv(name):
    x, y, w, h = L.REGIONS[name]

    def f(s, t):
        return (s / L.STRIP_LEN, 1 - (y + 2 + min(t * L.STRIP_PX, h - 4)) / L.ATLAS)
    return f


DK, LT = strip_uv("dark"), strip_uv("light")


def wrap(s0, s1):
    """Where a piece from s0 to s1 starts on a strip, so that it does not cross its end."""
    s = s0 % L.STRIP_LEN
    return 0.0 if s + (s1 - s0) > L.STRIP_LEN - 1e-6 else s


class Part:
    def __init__(s, name, mat):
        s.name, s.mat = name, mat
        s.v, s.f, s.uv, s.smooth = [], [], [], []

    def face(s, pts, uvs, out=None, inside=None, smooth=False):
        pts, uvs = [Vector(p) for p in pts], list(uvs)
        keep = [i for i in range(len(pts)) if (pts[i] - pts[i - 1]).length > 1e-6]
        if len(keep) < 3:
            return
        pts, uvs = [pts[i] for i in keep], [uvs[i] for i in keep]
        n = geometry.normal(pts)
        if n.length < 0.5:
            return
        if out is None and inside is not None:
            out = sum(pts, Vector()) / len(pts) - Vector(inside)
        if out is not None and n.dot(Vector(out)) < 0:
            pts.reverse()
            uvs.reverse()
        i = len(s.v)
        s.v += pts
        s.f.append(tuple(range(i, i + len(pts))))
        s.uv += uvs
        s.smooth.append(smooth)

    def build(s, origin=(0, 0, 0)):
        o = Vector(origin)
        me = bpy.data.meshes.new(s.name)
        me.from_pydata([tuple(v - o) for v in s.v], [], s.f)
        me.uv_layers.new(name="UVMap").data.foreach_set("uv", [c for uv in s.uv for c in uv])
        me.polygons.foreach_set("use_smooth", s.smooth)
        me.materials.append(bpy.data.materials.get(s.mat) or bpy.data.materials.new(s.mat))
        ob = bpy.data.objects.new(s.name, me)
        bpy.context.collection.objects.link(ob)
        ob.matrix_world = Matrix.Translation(o)
        return ob


def lines(a0, a1, edges=(), step=L.CELL):
    n = max(1, round((a1 - a0) / step))
    out = [a0 + (a1 - a0) * i / n for i in range(n + 1)]
    edges = [e for e in edges if a0 < e < a1]
    out = [v for i, v in enumerate(out) if i in (0, n) or all(abs(v - e) > 0.1 for e in edges)]
    return sorted({round(v, 6) for v in out + edges})


def cells(p, fn, us, vs, uv, out, skip=None):
    for i in range(len(us) - 1):
        for j in range(len(vs) - 1):
            if skip and skip(us[i], us[i + 1], vs[j], vs[j + 1]):
                continue
            c = [(us[i], vs[j]), (us[i + 1], vs[j]), (us[i + 1], vs[j + 1]), (us[i], vs[j + 1])]
            p.face([fn(a, b) for a, b in c], [uv(a, b) for a, b in c], out=out)


def loft(p, rings, sv, tv, uvf, closed=True, inside=None, out=None, smooth=False, s_off=0.0, caps=""):
    """Faces between rings of points. sv is the length along, tv across, in metres on a strip."""
    n = len(rings[0])
    for i in range(len(rings) - 1):
        u0 = wrap(sv[i] + s_off, sv[i + 1] + s_off)
        mid = inside[i] if inside else (sum(rings[i], Vector()) + sum(rings[i + 1], Vector())) / (2 * n)
        for k in range(n if closed else n - 1):
            m = (k + 1) % n
            q = [(i, k, k), (i + 1, k, k), (i + 1, m, k + 1), (i, m, k + 1)]
            p.face([rings[a][b] for a, b, _ in q], [uvf(u0 + sv[a] - sv[i], tv[t]) for a, _, t in q],
                   inside=None if out else mid, out=out, smooth=smooth)
    for c, r, d in (("0", rings[0], -1), ("1", rings[-1], 1)):
        if c in caps:
            cen = sum(r, Vector()) / n
            p.face(r, [uvf(0.05 + (q - cen).x + (q - cen).y, 0.1 + (q - cen).z + (q - cen).y) for q in r],
                   out=(rings[-1][0] - rings[0][0]) * d)


def box(p, b, uvf, grain=2, skip=""):
    x0, x1, y0, y1, z0, z1 = b
    c = Vector(((x0 + x1) / 2, (y0 + y1) / 2, (z0 + z1) / 2))
    lo, hi = Vector((x0, y0, z0)), Vector((x1, y1, z1))
    for ax in range(3):
        i, j = [k for k in range(3) if k != ax]
        for side, name in ((lo, "xyz"[ax] + "-"), (hi, "xyz"[ax] + "+")):
            if name in skip:
                continue
            pts, uvs = [], []
            for a, bb in ((0, 0), (1, 0), (1, 1), (0, 1)):
                v = Vector(side)
                v[i], v[j] = (lo, hi)[a][i], (lo, hi)[bb][j]
                pts.append(v)
                g, o = (i, j) if grain == i or (grain == ax and hi[i] - lo[i] > hi[j] - lo[j]) else (j, i)
                uvs.append(uvf(0.03 + (v[g] - lo[g]) % 1.9, 0.01 + v[o] - lo[o]))
            p.face(pts, uvs, inside=c)


def lathe(p, c, axis, prof, seg, uvf, s_off=0.0, cap=True):
    """prof is (distance along the axis, radius)."""
    axis = Vector(axis)
    e1 = axis.cross(UP if abs(axis.z) < 0.9 else Vector((1, 0, 0))).normalized()
    e2 = axis.cross(e1)
    rings = [[Vector(c) + axis * d + r * (math.cos(2 * math.pi * k / seg) * e1 + math.sin(2 * math.pi * k / seg) * e2)
              for k in range(seg)] for d, r in prof]
    sv = [d for d, _ in prof]
    tv = [0.1 * k / seg for k in range(seg + 1)]
    loft(p, rings, sv, tv, uvf, smooth=True, s_off=s_off, caps="1" if cap else "",
         inside=[Vector(c) + axis * (prof[i][0] + prof[i + 1][0]) / 2 for i in range(len(prof) - 1)])


# ---------------------------------------------------------------- stair shapes

def tread_z(x):
    return P.RISE * min(P.RISERS - 1, max(0, math.floor((x - L.SX0) / P.TREAD + 1e-6) + 1)) if x >= L.SX0 - 1e-6 else 0.0


def s_top(x):
    return L.nose(x) + L.STRING_UP


def s_bot(x):
    return max(0.0, L.nose(x) - L.STRING_DOWN)


OPEN = (P.CUPBOARD[0] + L.LAP, P.CUPBOARD[1] - L.LAP)  # the opening behind the doors


# ---------------------------------------------------------------- surfaces

def wall_part(p, wall, a0, a1, z0, z1, ae=(), ze=(), skip=None):
    al, zl = lines(a0, a1, ae), lines(z0, z1, ze)
    cells(p, lambda a, z: W(wall, a, z), al, zl, lambda a, z: panel_uv(wall, a, z), WALLS[wall][1].cross(UP), skip)


def walls():
    p = Part("Walls", "panel")
    wall_part(p, "west", 0, Y1 - Y0, 0, Z1)
    wall_part(p, "north", 0, X1 - X0, 0, Z1)
    wall_part(p, "east", 0, Y1 - L.SIDE_Y, 0, Z1)
    # the south wall, less what the stair hides
    wall_part(p, "south", 0, X1 - X0, 0, Z1, ae=[X1 - L.SX0, X1 - P.STAIR_WALL_X],
              skip=lambda a0, a1, z0, z1: z1 <= tread_z(X1 - a1) - P.RISE + 1e-6)
    return p


def trim():
    p = Part("Trim", "wood")
    h, d = P.SKIRTING
    skirt = [(d, 0), (d, h - 0.010), (d - 0.006, h), (0, h)]
    cove = [(0, Z1 - 0.040), (0.010, Z1 - 0.036), (0.022, Z1 - 0.012), (0.026, Z1)]
    xb0 = L.SX0 + (L.STRING_DOWN + h - P.RISE) / L.SLOPE  # where the string leaves the skirting free
    runs = {  # wall: (skirting, cove) as (a0, a1, mitre0, mitre1)
        "west": ((0, Y1 - Y0, 1, 1),) * 2,
        "north": ((0, X1 - X0, 1, 1),) * 2,
        "east": ((0, Y1 - L.SIDE_Y, 1, 0), (0, Y1 - L.SY1, 1, 0)),
        "south": ((X1 - L.SX0, X1 - X0, 0, 1), (X1 - P.STAIR_WALL_X, X1 - X0, 0, 1)),
        "side": ((0, X1 - xb0, 0, 0), None),
    }
    for wall, both in runs.items():
        for run, prof, ins, step, t0 in ((both[0], skirt, (0.003, 0.03), L.CELL, 0.0), (both[1], cove, (0.002, Z1 - 0.004), 2 * L.CELL, 0.12)):
            if not run:
                continue
            a0, a1, m0, m1 = run
            al = lines(a0, a1, step=step)
            seg = [math.dist(prof[k], prof[k + 1]) for k in range(len(prof) - 1)]
            tv = [t0 + sum(seg[:k]) for k in range(len(prof))]

            def ring(a):
                return [W(wall, a + dd if (m0 and a == a0) else a - dd if (m1 and a == a1) else a, z, dd) for dd, z in prof]

            loft(p, [ring(a) for a in al], al, tv, DK, closed=False, s_off=WALLS[wall][3],
                 inside=[W(wall, (al[i] + al[i + 1]) / 2, ins[1], ins[0]) for i in range(len(al) - 1)])
    return p


def floor():
    p = Part("Floor", "carpet")
    cells(p, lambda x, y: Vector((x, y, 0)), lines(X0, X1, [L.SX0]), lines(Y0, Y1, [L.STEP_Y1]),
          lambda x, y: (x / L.CARPET_TILE, y / L.CARPET_TILE), UP,
          skip=lambda xa, xb, ya, yb: xa >= L.SX0 - 1e-6 and yb <= L.STEP_Y1 + 1e-6)
    return p


def ceil_uv(x, y):
    return ((x - X0 + L.CEIL_OFF[0]) / L.CEIL_TILE, (y - Y0 + L.CEIL_OFF[1]) / L.CEIL_TILE)


def ceiling():
    p = Part("Ceiling", "ceiling")
    cells(p, lambda x, y: Vector((x, y, Z1)), lines(X0, X1, [P.STAIR_WALL_X]), lines(Y0, Y1, [L.SY1]), ceil_uv, -UP,
          skip=lambda xa, xb, ya, yb: xa >= P.STAIR_WALL_X - 1e-6 and yb <= L.SY1 + 1e-6)
    return p


def shaft():
    p = Part("Shaft_Walls", "panel")
    sx = P.STAIR_WALL_X
    wall_part(p, "south", 0, X1 - sx, Z1, L.TOP)
    wall_part(p, "east", Y1 - L.SY1, Y1 - Y0, Z1, L.TOP)
    al, zl = lines(sx - X1, 0), lines(Z1, L.TOP)
    cells(p, lambda a, z: W("shaft_n", a, z), al, zl, lambda a, z: panel_uv("shaft_n", a, z), (0, -1, 0))
    wall_part(p, "shaft_w", 0, L.SY1 - L.SY0, Z1, L.TOP)
    t = Part("Shaft_Top", "ceiling")
    cells(t, lambda x, y: Vector((x, y, L.TOP)), lines(sx, X1), lines(L.SY0, L.SY1), ceil_uv, -UP)
    c = Part("Shaft_Casing", "wood")
    y0, y1, z0, z1 = L.UP_DOOR
    cw, cd = L.CASING
    for b in ((X1 - cd, X1, L.SY0, y0, z0, z1 + cw), (X1 - cd, X1, y1, L.SY1, z0, z1 + cw), (X1 - cd, X1, y0, y1, z1, z1 + cw)):
        box(c, b, DK, grain=2 if b[5] - b[4] > 1 else 1, skip="x+")
    box(c, (X1 - 0.03, X1, L.SY0, L.SY1, z0 - 0.025, z0), DK, grain=1, skip="x+")  # the sill
    return [p, t, c]


def up_door():
    p = Part("Door", "wood")
    y0, y1, z0, z1 = L.UP_DOOR
    x = X1 - L.UP_DOOR_T
    yl, zl = lines(y0, y1, step=0.4), lines(z0, z1, step=0.4)
    cells(p, lambda y, z: Vector((x, y, z)), yl, zl, lambda y, z: region("updoor", (y - y0) / (y1 - y0), (z1 - z) / (z1 - z0)), (-1, 0, 0))
    for (ya, za), (yb, zb) in (((y0, z0), (y0, z1)), ((y0, z1), (y1, z1)), ((y1, z1), (y1, z0))):
        ln = math.dist((ya, za), (yb, zb))
        p.face([(X1, ya, za), (X1, yb, zb), (x, yb, zb), (x, ya, za)], [LT(0, 0), LT(ln, 0), LT(ln, 0.012), LT(0, 0.012)],
               inside=(X1, (y0 + y1) / 2, (z0 + z1) / 2))
    knob(p, (x, y1 - 0.07, z0 + 1.0), (-1, 0, 0), 1.3)
    return p.build(origin=(X1, y0, z0))


def light_switch():
    """A pine plate on the south wall with a dark toggle, which is its own node with the origin on its pivot."""
    (x, y, z), _ = P.LIGHT_SWITCH
    p = Part("Light_Switch", "wood")
    box(p, (x - 0.042, x + 0.042, y, y + 0.010, z - 0.06, z + 0.06), LT, skip="y-")
    plate = p.build(origin=(x, y, z))
    t = Part("Switch_Toggle", "wood")
    box(t, (x - 0.006, x + 0.006, y + 0.010, y + 0.026, z - 0.004, z + 0.020), lambda a, b: DK(1.9 + a, 0.3 + b), skip="y-")
    toggle = t.build(origin=(x, y + 0.010, z))
    return plate, toggle


def knob(p, c, axis, scale=1.0):
    prof = [(0, 0.006), (0.008, 0.006), (0.013, 0.014), (0.019, 0.016), (0.025, 0.013), (0.028, 0.006)]
    lathe(p, c, axis, [(d * scale, r * scale) for d, r in prof], 10, lambda s, t: DK(1.9 + s, 0.3 + t * 0.5))


# ---------------------------------------------------------------- stair

def steps():
    p = Part("Steps", "carpet")
    prof = [(L.SX0, 0.0)]
    for i in range(P.RISERS - 1):
        x, z = L.SX0 + i * P.TREAD, (i + 1) * P.RISE
        prof += [(x + dx, z + dz) for dx, dz in L.NOSING]
        prof.append((min(x + P.TREAD, X1 - 0.002), z))
    prof.append((X1 - 0.002, L.UPPER))
    ln = [0.0]
    for k in range(len(prof) - 1):
        ln.append(ln[-1] + math.dist(prof[k], prof[k + 1]))
    ys = lines(L.SY0, L.STEP_Y1)
    per = len(L.NOSING) + 1
    for k in range(len(prof) - 1):
        for j in range(len(ys) - 1):
            q = [(k, j), (k + 1, j), (k + 1, j + 1), (k, j + 1)]
            p.face([(prof[a][0], ys[b], prof[a][1]) for a, b in q], [(ys[b] / L.CARPET_TILE, ln[a] / L.CARPET_TILE) for a, b in q],
                   out=(prof[k][1] - prof[k + 1][1], 0, prof[k + 1][0] - prof[k][0]), smooth=k % per in (1, 2, 3))
    return p


def string():
    p = Part("String", "wood")
    ch = 0.004
    xz = L.SX0 + (Z1 + ch - L.STRING_UP - P.RISE) / L.SLOPE  # where its top goes through the ceiling
    xf = L.SX0 + (L.STRING_DOWN - P.RISE) / L.SLOPE  # where its bottom leaves the floor
    xs = sorted({round(v, 6) for v in [L.SX0 + k * P.TREAD for k in range(P.RISERS)] + [xz, xf]})
    dn = lambda x: L.nose(x) - L.STRING_DOWN
    for i in range(len(xs) - 1):
        xa, xb = xs[i], xs[i + 1]
        u0 = wrap(xa / COS, xb / COS)
        su = lambda x: u0 + (x - xa) / COS

        def quad(rows, out):
            """rows: two of (y, z(x), t(x))."""
            q = [(xa, rows[0]), (xb, rows[0]), (xb, rows[1]), (xa, rows[1])]
            p.face([(x, r[0], r[1](x)) for x, r in q], [DK(su(x), r[2](x)) for x, r in q], out=out)

        top = lambda x: s_top(x) - ch
        quad([(L.SY1, s_bot, lambda x: s_bot(x) - dn(x)), (L.SY1, lambda x: min(top(x), Z1), lambda x: min(top(x), Z1) - dn(x))], (0, 1, 0))
        quad([(L.SY1, top, lambda x: 0.346), (L.SY1 - ch, s_top, lambda x: 0.352)], (0, 1, 1))
        quad([(L.SY1 - ch, s_top, lambda x: 0.36), (L.STEP_Y1, s_top, lambda x: 0.40)], UP)
        low = lambda x: max(0.0, L.nose(x) - 0.2)
        quad([(L.STEP_Y1, s_top, lambda x: 0.25), (L.STEP_Y1, low, lambda x: 0.25 - (s_top(x) - low(x)))], (0, -1, 0))
        if s_bot(xb) > 0:
            quad([(L.SIDE_Y, s_bot, lambda x: 0.41), (L.SY1, s_bot, lambda x: 0.43)], -UP)
    return p


def side():
    p = Part("Side", "panel")
    xf = L.SX0 + (L.STRING_DOWN - P.RISE) / L.SLOPE
    xl = lines(xf, X1, OPEN)
    uv = lambda x, z: panel_uv("side", X1 - x, z)

    def quad(xa, xb, za, zb):
        q = [(xa, za(xa)), (xb, za(xb)), (xb, zb(xb)), (xa, zb(xa))]
        p.face([(x, L.SIDE_Y, z) for x, z in q], [uv(x, z) for x, z in q], out=(0, 1, 0))

    for i in range(len(xl) - 1):
        xa, xb = xl[i], xl[i + 1]
        if OPEN[0] - 1e-6 <= xa and xb <= OPEN[1] + 1e-6:
            quad(xa, xb, lambda x: 0.0, lambda x: L.DOOR_Z0 + L.LAP)
            quad(xa, xb, lambda x: L.door_top(x) - L.LAP, s_bot)
            continue
        zs = [0.0]
        while zs[-1] + L.CELL < s_bot(xa) - 0.1:
            zs.append(zs[-1] + L.CELL)
        for j in range(len(zs) - 1):
            quad(xa, xb, lambda x, z=zs[j]: z, lambda x, z=zs[j + 1]: z)
        quad(xa, xb, lambda x: zs[-1], s_bot)
    return p


def recess():
    p = Part("Recess", "wood")
    xa, xb = OPEN
    ya, yb, z0 = L.SIDE_Y - L.RECESS, L.SIDE_Y, L.DOOR_Z0 + L.LAP
    top = lambda x: L.door_top(x) - L.LAP
    uv = [region("black", 0.3, 0.3), region("black", 0.7, 0.3), region("black", 0.7, 0.7), region("black", 0.3, 0.7)]
    c = Vector(((xa + xb) / 2, (ya + yb) / 2, (z0 + top(xa)) / 2 + 0.01))
    xs = lines(xa, xb, step=0.72)
    for i in range(len(xs) - 1):
        a, b = xs[i], xs[i + 1]
        for pts in ([(a, ya, z0), (b, ya, z0), (b, ya, top(b)), (a, ya, top(a))],
                    [(a, ya, z0), (b, ya, z0), (b, yb, z0), (a, yb, z0)],
                    [(a, ya, top(a)), (b, ya, top(b)), (b, yb, top(b)), (a, yb, top(a))]):
            m = sum((Vector(q) for q in pts), Vector()) / 4
            p.face(pts, uv, out=Vector(((a + b) / 2, (ya + yb) / 2, (z0 + top((a + b) / 2)) / 2)) - m)
    for x, o in ((xa, 1), (xb, -1)):
        p.face([(x, ya, z0), (x, yb, z0), (x, yb, top(x)), (x, ya, top(x))], uv, out=(o, 0, 0))
    return p


def cupboard_door(i, a, b):
    name = "door%d" % (i + 1)
    p = Part("Cupboard_Door_%d" % (i + 1), "wood")
    z0, T, t = L.DOOR_Z0, L.door_top, L.DOOR_T
    rx, ry, rw, rh = L.REGIONS[name]

    def inset(m, mt):
        return [(a + m, z0 + m), (b - m, z0 + m), (b - m, T(b - m) - mt), (a + m, T(a + m) - mt)]

    def uv(x, z):
        return ((rx + (x - a) * L.DOOR_PX) / L.ATLAS, 1 - (ry + (T(b) - z) * L.DOOR_PX) / L.ATLAS)

    pt = lambda q, d: Vector((q[0], L.SIDE_Y + d, q[1]))
    mix = lambda q, r, f: (q[0] + (r[0] - q[0]) * f, q[1] + (r[1] - q[1]) * f)
    cen = Vector(((a + b) / 2, L.SIDE_Y + t / 2, (z0 + T(a)) / 2))

    def band(la, da, lb, db, edge=False):
        for k in range(4):
            m = (k + 1) % 4
            ln = math.dist(la[k], la[m])
            n = max(1, math.ceil(ln / 0.36))
            for j in range(n):
                f0, f1 = j / n, (j + 1) / n
                q = [(mix(la[k], la[m], f0), da), (mix(la[k], la[m], f1), da), (mix(lb[k], lb[m], f1), db), (mix(lb[k], lb[m], f0), db)]
                uvs = [LT(ln * f0, 0.02), LT(ln * f1, 0.02), LT(ln * f1, 0.038), LT(ln * f0, 0.038)] if edge else [uv(*c) for c, _ in q]
                p.face([pt(c, d) for c, d in q], uvs, inside=cen if edge else None, out=None if edge else (0, 1, 0))

    def sheet(lp, d, out):
        n = max(1, math.ceil((lp[3][1] - lp[0][1]) / 0.36))
        for j in range(n):
            for h in range(2):
                c = [(h / 2, j / n), ((h + 1) / 2, j / n), ((h + 1) / 2, (j + 1) / n), (h / 2, (j + 1) / n)]
                q = [mix(mix(lp[0], lp[1], fx), mix(lp[3], lp[2], fx), fz) for fx, fz in c]
                p.face([pt(c_, d) for c_ in q], [uv(*c_) for c_ in q], out=out)

    O, O1 = inset(0, 0), inset(L.ROUND, L.ROUND)
    I, Pn = inset(L.FRAME, L.FRAME_TOP), inset(L.FRAME + L.CHAMFER, L.FRAME_TOP + L.CHAMFER)
    band(O, 0, O, t - L.ROUND, edge=True)
    band(O, t - L.ROUND, O1, t)
    band(O1, t, I, t)
    band(I, t, Pn, t - L.PANEL_IN)
    sheet(Pn, t - L.PANEL_IN, (0, 1, 0))
    sheet(O, 0, (0, -1, 0))
    knob(p, (b - L.FRAME / 2, L.SIDE_Y + t, min(1.0, z0 + (T(b) - z0) * 0.55)), (0, 1, 0))
    return p.build(origin=(a, L.SIDE_Y, z0))


def rail():
    p = Part("Rail", "wood")
    # newel: a chamfered square post with a cap
    cx, cy, nh = L.SX0 - L.NEWEL / 2, L.SY1 - 0.056, L.NEWEL_H
    h = L.NEWEL / 2

    def octo(z, hh, c=0.008):
        q = [(hh, -(hh - c)), (hh, hh - c), (hh - c, hh), (-(hh - c), hh), (-hh, hh - c), (-hh, -(hh - c)), (-(hh - c), -hh), (hh - c, -hh)]
        return [Vector((cx + x, cy + y, z)) for x, y in q]

    prof = [(0, h), (0.10, h), (0.105, h + 0.008), (0.16, h + 0.008), (0.17, h), (0.45, h), (0.75, h), (nh - 0.12, h), (nh - 0.11, h + 0.011),
            (nh - 0.075, h + 0.011), (nh - 0.068, h + 0.002), (nh - 0.055, h + 0.002), (nh - 0.048, h + 0.011), (nh - 0.03, h + 0.011), (nh, 0.018)]
    rings = [octo(z, hh) for z, hh in prof]
    tv = [0.0]
    for k in range(8):
        tv.append(tv[-1] + (rings[0][(k + 1) % 8] - rings[0][k]).length)
    loft(p, rings, [z for z, _ in prof], tv, DK, inside=[Vector((cx, cy, (prof[i][0] + prof[i + 1][0]) / 2)) for i in range(len(prof) - 1)], caps="1")
    # handrail
    w, d = L.RAIL_W / 2, L.RAIL_D
    sec = [(-w, -d), (-w, -0.016), (-w + 0.006, -0.005), (-w + 0.016, 0), (w - 0.016, 0), (w - 0.006, -0.005), (w, -0.016), (w, -d)]
    xa, xb = cx, X1 - 0.12
    xs = lines(xa, xb, step=0.38)
    rings = [[Vector((x, L.RAIL_Y + dy, L.nose(x) + P.RAIL_H + dz)) for dy, dz in sec] for x in xs]
    tv = [0.0]
    for k in range(8):
        tv.append(tv[-1] + math.dist(sec[k], sec[(k + 1) % 8]))
    loft(p, rings, [x / COS for x in xs], [0.2 + t for t in tv], DK, caps="1", smooth=False)
    # balusters, two a tread, as far as they are under the ceiling
    n = 0
    for k in range(P.RISERS):
        for f in (0.25, 0.75):
            x = L.SX0 + (k + f) * P.TREAD
            zb, zt = s_top(x) - 0.014, L.nose(x) + P.RAIL_H - d + 0.014
            if L.nose(x) + P.RAIL_H > Z1:
                continue
            lathe(p, (x, L.RAIL_Y, zb), UP, [(t * (zt - zb), r) for t, r in L.BALUSTER], L.BALUSTER_SEG, DK, s_off=0.17 * n, cap=False)
            n += 1
    return p


# ---------------------------------------------------------------- materials, export

def material(name, stem, repeat, rough):
    mat = bpy.data.materials.get(name) or bpy.data.materials.new(name)
    mat.use_nodes = True
    mat.use_backface_culling = True
    nt = mat.node_tree
    bsdf = nt.nodes["Principled BSDF"]

    def tex(kind, cs):
        nd = nt.nodes.new("ShaderNodeTexImage")
        nd.image = bpy.data.images.load(os.path.join(HERE, "textures", "shell_%s_%s.png" % (stem, kind)))
        nd.image.colorspace_settings.name = cs
        nd.extension = "REPEAT" if repeat else "EXTEND"
        return nd

    nt.links.new(tex("basecolor", "sRGB").outputs[0], bsdf.inputs["Base Color"])
    bsdf.inputs["Roughness"].default_value = rough
    nm = nt.nodes.new("ShaderNodeNormalMap")
    nt.links.new(tex("normal", "Non-Color").outputs[0], nm.inputs["Color"])
    nt.links.new(nm.outputs[0], bsdf.inputs["Normal"])
    t = tex("orm", "Non-Color")
    sep = nt.nodes.new("ShaderNodeSeparateColor")
    nt.links.new(t.outputs[0], sep.inputs[0])
    nt.links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
    nt.links.new(sep.outputs["Blue"], bsdf.inputs["Metallic"])
    grp = bpy.data.node_groups.get("glTF Material Output") or bpy.data.node_groups.new("glTF Material Output", "ShaderNodeTree")
    if "Occlusion" not in grp.interface.items_tree:
        grp.interface.new_socket("Occlusion", in_out="INPUT", socket_type="NodeSocketFloat")
    g = nt.nodes.new("ShaderNodeGroup")
    g.node_tree = grp
    nt.links.new(sep.outputs["Red"], g.inputs["Occlusion"])


def join(name, parts):
    obs = [q.build() for q in parts]
    if len(obs) > 1:
        bpy.ops.object.select_all(action="DESELECT")
        for o in obs:
            o.select_set(True)
        bpy.context.view_layer.objects.active = obs[0]
        bpy.ops.object.join()
    o = obs[0]
    o.name = o.data.name = name
    return o


def main():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.scene.unit_settings.system = "METRIC"
    for name, stem, rep, rough in (("carpet", "carpet", True, 0.95), ("panel", "panel", True, 0.5), ("ceiling", "ceiling", True, 0.9),
                                   ("wood", "wood", False, 0.4)):
        material(name, stem, rep, rough)
    root = bpy.data.objects.new("RecShell", None)
    bpy.context.collection.objects.link(root)
    obs = [join("Floor", [floor()]), join("Walls", [walls()]), join("Trim", [trim()]), join("Ceiling", [ceiling()]),
           join("Stair", [steps(), string(), side(), recess()]), join("Rail", [rail()])]
    sh = join("Shaft", shaft())
    obs.append(sh)
    for i, (a, b) in enumerate(L.doors()):
        obs.append(cupboard_door(i, a, b))
    dr = up_door()
    plate, toggle = light_switch()
    obs.append(plate)
    for o in obs:
        o.parent = root
    dr.parent = sh
    toggle.parent = plate
    toggle.location = Vector(toggle.location) - Vector(plate.location)
    obs += [dr, toggle]
    bpy.context.view_layer.update()
    tri = {}
    for o in obs:
        bm = bmesh.new()
        bm.from_mesh(o.data)
        bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)
        bmesh.ops.triangulate(bm, faces=bm.faces)
        bm.to_mesh(o.data)
        bm.free()
        tri[o.name] = len(o.data.polygons)
    print("TRIS", sum(tri.values()), tri)
    bpy.ops.export_scene.gltf(filepath=os.path.join(HERE, "shell.glb"), export_format="GLB", export_tangents=True,
                              export_animations=False, export_yup=True, export_image_format="AUTO", export_cameras=False, export_lights=False)
    path = os.path.join(HERE, "shell.blend")
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=path)
    bpy.ops.file.make_paths_relative()
    bpy.ops.wm.save_as_mainfile(filepath=path)


main()
