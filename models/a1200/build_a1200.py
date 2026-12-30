"""Build the Amiga 1200. Run through build.sh:
  blender -b --python-exit-code 1 -P build_a1200.py -- geo|final <workdir>"""

import json
import math
import os
import struct
import sys

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import layout as L

STAGE, WORK = sys.argv[sys.argv.index("--") + 1:][:2]
MATS = ("case well groove black steel shell pins blue red white yellow brown badge foot button ledwin led keylight keydark logo label").split()
M = {n: i for i, n in enumerate(MATS)}


def new_obj(name, verts, faces, mat, smooth=False):
    me = bpy.data.meshes.new(name)
    me.from_pydata([tuple(v) for v in verts], [], faces)
    for n in MATS:
        me.materials.append(bpy.data.materials.get(n) or bpy.data.materials.new(n))
    me.polygons.foreach_set("material_index", [M[mat]] * len(faces))
    me.polygons.foreach_set("use_smooth", [smooth] * len(faces))
    ob = bpy.data.objects.new(name, me)
    bpy.context.collection.objects.link(ob)
    bm = bmesh.new()
    bm.from_mesh(me)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(me)
    bm.free()
    return ob


def prism(poly, a, b, axis, mat, smooth=False, cap0=True):
    """Extrude a 2D polygon from a to b along an axis; the 2D axes are the
    other two in x, y, z order."""
    n = len(poly)
    vs = [{"x": (t, p, q), "y": (p, t, q), "z": (p, q, t)}[axis] for t in (a, b) for p, q in poly]
    fs = [(i, (i + 1) % n, n + (i + 1) % n, n + i) for i in range(n)]
    fs.append(tuple(range(n, 2 * n)))
    if cap0:
        fs.append(tuple(range(n)))
    ob = new_obj("p", vs, fs, mat)
    if smooth:
        for i in range(n):
            ob.data.polygons[i].use_smooth = True
    return ob


def lathe(cx, cz, rings, mat, seg=16, axis="y", close=True):
    """Rings of (radius, position along the axis) around a point."""
    vs, fs = [], []
    for r, t in rings:
        for i in range(seg):
            a = 2 * math.pi * i / seg
            p, q = cx + r * math.cos(a), cz + r * math.sin(a)
            vs.append((p, t, q) if axis == "y" else (p, q, t))
    for k in range(len(rings) - 1):
        fs += [(k * seg + i, k * seg + (i + 1) % seg, (k + 1) * seg + (i + 1) % seg, (k + 1) * seg + i) for i in range(seg)]
    if close:
        fs.append(tuple(range((len(rings) - 1) * seg, len(rings) * seg)))
    return outward(new_obj("p", vs, fs, mat, True))


def outward(ob):
    """Turn an open shell so that its first face looks away from its axis."""
    me = ob.data
    f = me.polygons[0]
    if (f.center - sum((v.co for v in me.vertices), Vector()) / len(me.vertices)).dot(f.normal) < 0:
        me.flip_normals()
    return ob


def rect(x0, x1, y0, y1):
    return [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]


def rrect(x0, x1, y0, y1, r, seg=3):
    rs = r if isinstance(r, tuple) else (r,) * 4
    out = []
    for (cx, cy, a), r in zip(((x1, y1, 0), (x0, y1, 90), (x0, y0, 180), (x1, y0, 270)), rs):
        sx, sy = -1 if cx == x1 else 1, -1 if cy == y1 else 1
        for i in range(seg + 1):
            t = math.radians(a + 90 * i / seg)
            out.append((cx + sx * r + r * math.cos(t), cy + sy * r + r * math.sin(t)))
    return out


def circle(cx, cy, r, seg=20):
    return [(cx + r * math.cos(2 * math.pi * i / seg), cy + r * math.sin(2 * math.pi * i / seg)) for i in range(seg)]


def join(obs, name):
    bpy.ops.object.select_all(action="DESELECT")
    for o in obs:
        o.select_set(True)
    bpy.context.view_layer.objects.active = obs[0]
    if len(obs) > 1:
        bpy.ops.object.join()
    obs[0].name = obs[0].data.name = name
    return obs[0]


def boolean(ob, cutter, op, own=False):
    m = ob.modifiers.new("b", "BOOLEAN")
    m.operation, m.object, m.solver, m.use_self = op, cutter, "EXACT" if own else "MANIFOLD", own
    m.material_mode = "INDEX"
    bpy.ops.object.select_all(action="DESELECT")
    bpy.context.view_layer.objects.active = ob
    ob.select_set(True)
    bpy.ops.object.modifier_apply(modifier=m.name)
    bpy.data.objects.remove(cutter)


# ---------------------------------------------------------------- case

def slab(prof, xl, xr, R, seg=3):
    """A (y, z) profile swept across, with its ends rounded over by R. The
    sides are where the functions xl and xr of z say."""
    P = [Vector(p) for p in prof]
    n = len(P)
    area = sum(P[i - 1].x * P[i].y - P[i].x * P[i - 1].y for i in range(n))
    inward = []
    for i in range(n):
        a, b = (P[i] - P[i - 1]).normalized(), (P[(i + 1) % n] - P[i]).normalized()
        na, nb = Vector((-a.y, a.x)), Vector((-b.y, b.x))
        m = (na + nb).normalized()
        inward.append(m / max(m.dot(na), 0.6) * (1 if area > 0 else -1))
    secs = [(R * (1 - math.cos(t)), R * (1 - math.sin(t))) for t in (math.pi / 2 * i / seg for i in range(seg + 1))]
    secs = [(-1, i, d) for i, d in secs[::-1]][::-1]
    secs = [(-1, R * (1 - math.cos(math.pi / 2 * i / seg)), R * (1 - math.sin(math.pi / 2 * i / seg))) for i in range(seg + 1)]
    # From the flat end of the left side to the full profile, then back on the right
    vs, fs = [], []
    order = [(-1, d_x, d_p) for _, d_x, d_p in secs] + [(1, d_x, d_p) for _, d_x, d_p in reversed(secs)]
    for s, dx, dp in order:
        for p, m in zip(P, inward):
            q = p + m * dp
            x = xl(q.y) + dx if s < 0 else xr(q.y) - dx
            vs.append((x, q.x, q.y))
    k = len(order)
    for s in range(k - 1):
        for i in range(n):
            fs.append((s * n + i, s * n + (i + 1) % n, (s + 1) * n + (i + 1) % n, (s + 1) * n + i))
    fs += [tuple(range(n)), tuple(range((k - 1) * n, k * n))]
    return new_obj("s", vs, fs, "case", True)


def well_polys():
    c, d = L.WELL_C
    X = lambda u: L.OX + u * L.U
    Y = lambda v: -v * L.U
    box = lambda u0, u1, v0, v1: rect(X(u0) - c, X(u1) + c, Y(v1) - d, Y(v0) + d)
    f = -1.5, -.5
    main = [(X(0) - c, Y(0) + d), (X(0) - c, Y(4) - d), (X(.75) - c, Y(4) - d), (X(.75) - c, Y(5) - d),
            (X(14.75) + c, Y(5) - d), (X(14.75) + c, Y(4) - d), (X(15.5) + c, Y(4) - d), (X(15.5) + c, Y(0) + d)]
    arrows = [(X(16) - c, Y(4) - d), (X(19) + c, Y(4) - d), (X(19) + c, Y(3) + d), (X(18) + c, Y(3) + d),
              (X(18) + c, Y(2) + d), (X(17) - c, Y(2) + d), (X(17) - c, Y(3) + d), (X(16) - c, Y(3) + d)]
    return [main, arrows, box(0, 1, *f), box(1.5, 7.75, *f), box(8.25, 14.5, *f), box(16, 19, 0, 1), box(19.5, 23.5, 0, 5)]


def dshape(cx, cz, w, h, r=2.4, d=None, seg=3):
    """D-sub outline, wide side up, in (x, z)."""
    d = h * .18 if d is None else d
    pts = [(cx - w, cz + h), (cx - w + d, cz - h), (cx + w - d, cz - h), (cx + w, cz + h)]
    out = []
    for i, p in enumerate(pts):
        p, a, b = Vector(p), Vector(pts[i - 1]), Vector(pts[(i + 1) % 4])
        s, e = p + (a - p).normalized() * r, p + (b - p).normalized() * r
        for k in range(seg + 1):
            t = k / seg
            out.append(tuple((1 - t) ** 2 * s + 2 * t * (1 - t) * p + t * t * e))
    return out


def body():
    F = L.floor
    st, sl = L.STEP, L.SLAT
    deck = [(st + 5, L.LIP_F), (st + 4.0, -13), (st + .55, -1.2), (st - .3, -.25), (st - 1.3, 0),
            (-114.0, 0), (-117.6, -.45), (-120.7, -1.75), (-123.0, -3.9), (-124.2, -6.2), (L.NOSE, -7.4),
            (-124.2, -9.2), (-122.8, -11.9), (-120.3, -14.0), (-116.8, L.LIP_F), (-60, L.LIP_F)]
    side = lambda z: 233.3 - .09 * z
    ob = slab(deck, lambda z: -side(z), side, 1.9)

    y4, y5 = 37.7, 41.5
    lift = 1.45 * math.sqrt(1 + L.SLOPE ** 2)
    rear = [(-1.0, sl - 1.2), (.1, sl), (113.0, sl), (114.0, sl - .5), (118.0, -13.4), (118.7, -14.7), (119.4, L.SEAM_R), (119.2, -44.6),
            (118.0, -46.2), (116.4, L.LIP_R), (y5, L.LIP_R), (y4 + .5, F(y4) + lift + .8), (y4 - .7, F(y4) + lift), (-.9, F(-.9) + lift),
            (-2.1, F(-1) + lift + .9), (-2.6, L.SEAM_R)]
    housing = slab(rear, lambda z: -241.2 + .08 * (z - sl), lambda z: 243.8 - .06 * (z - sl), 1.7)

    base = [(L.REAR + .1, -14), (L.REAR - .1, F(95) + 3), (L.REAR - .8, F(95) + 1.0), (94.6, F(94.6)), (-98.0, F(-98)), (-103, L.LIP_F + 1.6), (-103, -6)]
    bx = lambda z: 232.0 + .113 * (z + 15)
    plinth = slab(base, lambda z: -bx(z), bx, 1.8)
    boolean(ob, housing, "UNION")
    boolean(ob, plinth, "UNION")

    cut = [prism(p, L.WELL_Z, 6, "z", "well") for p in well_polys()]
    for y in L.GROOVES:
        cut.append(prism(rect(-L.GROOVE_X, L.GROOVE_X, y - 1.5, y + 1.5), sl - 2.2, sl + 4, "z", "groove"))
    for _, y0, y1 in L.LEDS:
        cut.append(prism(rect(*L.LED_X, y0, y1), -1.4, 3, "z", "ledwin"))
    b = L.BADGE
    cut.append(prism(rrect(*b, 1.0), -.35, 3, "z", "badge"))

    bay = []
    # Floppy bay: the front panel, the recess for the thumb, the rear block, the slot
    (sy0, sz0), (sy1, sz1) = L.SLANT
    sm = sz1
    curve = [(38.0, sl + 2), (38.0, sl), (38.4, -11.5), (39.2, -14.6), (40.6, -17.6), (41.6, -19.4), (41.4, -20.6)]
    bay.append(prism([(sy0 - .5, sl + 2), (sy0, sl), (sy1, sm), (43, sm), (43, -20.6)] + curve[::-1][1:], 237.0, 260, "x", "case"))
    end2 = [(86.0, sl + 2), (86.0, sl), (85.6, -12), (84.6, -15.6), (83.0, -18.6), (82.8, -20.4)]
    bay.append(prism(curve + [(41.4, sm - .002), (82.8, sm - .002)] + end2[::-1], 235.0, 260, "x", "case"))
    hx2 = 239.0
    bay.append(prism(end2 + [(82.8, sm - .001), (130, sm - .001), (130, sl + 2)], hx2, 260, "x", "case"))
    top = [(sy1 - 1.6, -20.6), (41.6, -20.6), (41.6, -17.2), (83.0, -17.2), (83.0, -20.2), (L.SLOT[1], -20.2)]
    bay.append(prism([(sy1, sm), (L.SLOT[1], sm)] + top[::-1], 214, 260, "x", "black"))
    ty, tz, tr = L.THUMB
    for y0, y1 in ((L.SLANT[1][0] - .4, 39.9), (84.6, L.SLOT[1])):
        bay.append(prism(rect(y0, y1, sm - 3.0, sm + .5), 214, 243.3, "x", "black"))
    a0 = math.asin((sm + 2.3 - tz) / tr)
    n = 12
    arc = [(ty + tr * math.cos(a), tz + tr * math.sin(a)) for a in (a0 - (math.pi + 2 * a0) * i / n for i in range(n + 1))]
    k = .86
    inner = [(ty + (y - ty) * k, sm + 2.3 + (z - sm - 2.3) * .8) for y, z in arc]
    vs = [(248, y, z) for y, z in arc] + [(237.6, y, z) for y, z in inner]
    m = len(arc)
    bay.append(new_obj("c", vs, [(i, (i + 1) % m, m + (i + 1) % m, m + i) for i in range(m)] + [tuple(range(m)), tuple(range(m, 2 * m))], "case"))
    bay.append(prism([(L.CREASE, sm - 1.5), (L.CREASE + .6, -60), (130, -60), (130, sm - 1.5)], 243.9, 260, "x", "case"))
    y0, y1, z0, z1 = L.BUTTON
    bay.append(prism(rrect(y0 - .9, y1 + .9, z0 - .8, z1 + .8, 1.6), 236, 260, "x", "black"))

    # Card slot on the left, level with the table
    q = lambda y, h: (y, F(y) + h)
    for h0, h1, d, mt in ((1.0, 6.7, 227.4, "case"), (2.8, 6.5, 205, "black")):
        cut.append(prism([q(-58.2, h0), q(-1.5, h0), q(-1.5, h1), q(-58.2, h1)], -238, -d, "x", mt))

    # Rear openings
    O, z0, z1 = 112, *L.PORT_Z
    dep = L.REAR - 2.4
    for p in L.PORTS:
        cut.append(prism(rrect(p[1], p[2], z0, z1, 3.4), dep, O, "y", "steel"))
    for a, b_ in (L.AUDIO, L.COMP, L.RF):
        cut.append(prism(rrect(a, b_, -67.6, -56.4, 5.5, 5), dep - 2, O, "y", "black"))
    x0, x1, z0, z1 = L.POWER
    cut.append(prism(rrect(x0, x1, z0, z1, .8), dep - .2, O, "y", "case"))
    cut.append(prism(rrect(x0 + 2.0, x1 - .8, z0 + 2.0, z1 - .4, 1.2), 82, O, "y", "black"))
    boolean(ob, join(cut, "cut"), "DIFFERENCE", True)
    for c in bay:
        boolean(ob, c, "DIFFERENCE")
    for t in (1, -1):
        q = [(ty + t * (y - ty), z) for y, z in ((40.2, -30), (40.7, -25.6), (41.6, -24.5), (44.8, -24.5), (46.7, -27.0), (48.0, -28.8))]
        boolean(ob, prism(q, 238.4, 244.85, "x", "case"), "UNION")

    ex = []
    zc = -62.5
    for kind, x0, x1, sp, hw, (n1, n2) in L.PORTS:
        cx = (x0 + x1) / 2
        male = kind[-1] == "M"
        w, h = hw, 4.4
        out, inn = dshape(cx, zc, w, h + .6), dshape(cx, zc, w - .8, h - .2)
        yb, yf = dep - .1, L.REAR + 1.8
        k = len(out)
        vs = [(x, yb, z) for x, z in out] + [(x, yf, z) for x, z in out] + [(x, yf, z) for x, z in inn] + [(x, yf - (4.2 if male else .5), z) for x, z in inn]
        fs = [(r * k + i, r * k + (i + 1) % k, (r + 1) * k + (i + 1) % k, (r + 1) * k + i) for r in range(3) for i in range(k)]
        ex.append(outward(new_obj("e", vs, fs, "shell", True)))
        face = new_obj("e", [(x, yf - (4.1 if male else .45), z) for x, z in inn], [tuple(range(k))], "blue" if cx > 140 else "black")
        up(face, (0, 1, 0))
        ex.append(face)
        for s in (-1, 1):
            ex.append(lathe(cx + s * sp / 2, zc, [(2.7, yb), (2.7, L.REAR + .6), (1.5, L.REAR + .7), (1.35, L.REAR - 1.0)], "shell", 6))
        if male:
            for num, dz in ((n1, 1.42), (n2, -1.42)):
                for i in range(num):
                    x = cx + (i - (num - 1) / 2) * 2.77
                    ex.append(lathe(x, zc + dz, [(.5, yf - 4.1), (.5, yf - .9), (.2, yf - .5)], "pins", 4))
    for x, mt in ((L.AUDIO_X[0], "red"), (L.AUDIO_X[1], "white"), (L.COMP_X, "yellow"), (L.RF_X, "brown")):
        r = 4.1 if mt != "brown" else 4.6
        ex.append(lathe(x, L.RCA_Z, [(r, dep - 2.1), (r, L.REAR + 3.4), (r - .35, L.REAR + 3.7), (3.3, L.REAR + 3.7)], "shell", 18, close=False))
        ex.append(lathe(x, L.RCA_Z, [(3.3, L.REAR + 3.7), (3.3, L.REAR + 3.2), (1.7, L.REAR + 3.2), (1.6, L.REAR - 1.5)], mt, 18))
        ex[-1].data.flip_normals()
    # Eject button, a node of its own
    y0, y1, z0, z1 = L.BUTTON
    ra, rb = rrect(y0, y1, z0, z1, 1.3), rrect(y0 + .8, y1 - .8, z0 + .8, z1 - .8, 1.0)
    k = len(ra)
    vs = [(t, y, z) for t, ring in ((236.2, ra), (246.4, ra), (247.3, rb)) for y, z in ring]
    button = new_obj("Button_Eject", vs, [(r * k + i, r * k + (i + 1) % k, (r + 1) * k + (i + 1) % k, (r + 1) * k + i) for r in range(2) for i in range(k)]
                      + [tuple(range(2 * k, 3 * k))], "button", True)
    # Feet, square to the table
    t = Matrix.Rotation(-L.TILT, 4, "X")
    for x, y in L.FEET:
        h = (F(y) - L.table(y)) * math.cos(L.TILT)
        o = lathe(0, 0, [(6.25, 1.5), (6.2, -h * .3), (5.3, .6 - h), (4.7, -h)], "foot", 16, "z")
        o.data.transform(Matrix.Translation((x, y, F(y))) @ t)
        o.data.update()
        ex.append(o)

    bm = bmesh.new()
    bm.from_mesh(ob.data)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=0.02)
    bmesh.ops.dissolve_degenerate(bm, dist=0.02, edges=bm.edges)
    bmesh.ops.dissolve_limit(bm, angle_limit=math.radians(0.4), verts=bm.verts, edges=bm.edges, delimit={"MATERIAL"})
    bmesh.ops.triangulate(bm, faces=bm.faces, ngon_method="BEAUTY")
    bm.to_mesh(ob.data)
    bm.free()
    print("OPEN", sum(len(e.link_faces) != 2 for e in open_edges(ob)))
    patch(ob, "logo", (68, 194, 6, 31), 1)
    patch(ob, "label", (-28, 26, 10.5, 65.5), -1)
    return smooth(join([ob] + ex, "A1200_Body")), smooth(button)


def smooth(ob):
    me = ob.data
    bm = bmesh.new()
    bm.from_mesh(me)
    bmesh.ops.triangulate(bm, faces=bm.faces)
    bm.to_mesh(me)
    bm.free()
    me.polygons.foreach_set("use_smooth", [True] * len(me.polygons))
    me.set_sharp_from_angle(angle=math.radians(34))
    return ob


def patch(ob, mat, box, side):
    """Give part of the deck (side 1) or the floor its own texture island."""
    bm = bmesh.new()
    bm.from_mesh(ob.data)
    x0, x1, y0, y1 = box

    def sel():
        out = []
        for f in bm.faces:
            c = f.calc_center_median()
            on = abs(c.z) < .01 if side > 0 else abs(c.z - L.floor(c.y)) < .05
            v = [q.co for q in f.verts]
            if on and max(q.x for q in v) > x0 and min(q.x for q in v) < x1 and max(q.y for q in v) > y0 and min(q.y for q in v) < y1:
                out.append(f)
        return out

    for co, no in (((x0, 0, 0), (1, 0, 0)), ((x1, 0, 0), (1, 0, 0)), ((0, y0, 0), (0, 1, 0)), ((0, y1, 0), (0, 1, 0))):
        fs = sel()
        bmesh.ops.bisect_plane(bm, geom=fs + list({e for f in fs for e in f.edges}) + list({v for f in fs for v in f.verts}), dist=.001, plane_co=co, plane_no=no)
    inside = [f for f in sel() if x0 < f.calc_center_median().x < x1 and y0 < f.calc_center_median().y < y1]
    for f in inside:
        f.material_index = M[mat]
    bmesh.ops.triangulate(bm, faces=bm.faces)
    bm.to_mesh(ob.data)
    bm.free()


def open_edges(ob):
    bm = bmesh.new()
    bm.from_mesh(ob.data)
    global _keep
    _keep = bm
    return bm.edges


def up(ob, d):
    """Make an open surface face d."""
    bm = bmesh.new()
    bm.from_mesh(ob.data)
    bm.faces.ensure_lookup_table()
    f = max(bm.faces, key=lambda f: abs(f.normal.dot(Vector(d))) * f.calc_area())
    if f.normal.dot(Vector(d)) < 0:
        bmesh.ops.reverse_faces(bm, faces=bm.faces)
    bm.to_mesh(ob.data)
    bm.free()
    return ob


# ---------------------------------------------------------------- keys

BOTTOM = -6.8
LEVELS = ((0, 0, .9), (.45, .36, 1.1), (.93, .93, 1.9), (.985, 1.0, 2.1), (1.0, 1.13, 2.0))  # height, lean, corner


def key_shape(name, row, w):
    """Front and rear edge at the bottom and top, and the top's heights."""
    zf, zb = L.CAP_Z[row]
    y0, y1, t0, t1 = -9.1, 9.1, *L.CAP_Y
    if name in ("RETURN", "KP_ENTER"):
        y0, t0, zf = y0 - L.U, t0 - L.U, L.CAP_Z[row + 1][0]
    if name == "SPACE":
        t0, t1, zf, zb = -6.6, 7.8, 9.4, 5.2
    return y0, y1, t0, t1, zf, zb


def dish(name, w, x, y, hw, yc, hy):
    t = min(abs(x) / hw, 1)
    if name == "SPACE":
        return .9 * (1 - ((y - yc) / hy) ** 2)
    if name == "RETURN":
        return 0
    if name in ("F", "J"):
        return -1.3 * (1 - t * t) * (1 - .6 * ((y - yc) / hy) ** 2)
    return -.6 * (1 - t * t) if w <= 1.25 else -.32 * (1 - t ** 4)


def key_top(name, row, w):
    """The top surface as a function of x and y."""
    y0, y1, t0, t1, zf, zb = key_shape(name, row, w)
    hw = w * L.U / 2 - .42 - 3.0
    return lambda x, y: zf + (zb - zf) * (y - t0) / (t1 - t0) + dish(name, w, x, y, hw, (t0 + t1) / 2, (t1 - t0) / 2)


def make_key(name, row, w, dark):
    y0, y1, t0, t1, zf, zb = key_shape(name, row, w)
    half = w * L.U / 2 - .42
    top = key_top(name, row, w)
    side = 3.0
    ell = name == "RETURN"
    space = name == "SPACE"

    def outline(k, r):
        x0, x1 = -half + side * k, half - side * k
        a, b = y0 + (t0 - y0) * k, y1 + (t1 - y1) * k
        if space:
            r = min(r, 1.2)
        if not ell:
            nx = 2 if w <= 1.25 else 3
            c = rrect(x0, x1, a, b, r, 3)
            c, q = c[0:4], [c[4:8], c[8:12], c[12:16]]
            lerp = lambda p, s: [(p[0] + (s[0] - p[0]) * i / nx, p[1]) for i in range(1, nx)]
            return c + lerp(c[-1], q[0][0]) + q[0] + q[1] + lerp(q[1][-1], q[2][0]) + q[2]
        # The lower row starts a quarter unit further in
        xi = x0 + .25 * L.U
        m = -9.1 + 3.0 * k
        R = lambda cx, cy, sx, sy, a0, rr: [(cx + sx * rr + rr * math.cos(math.radians(a0 + 30 * i)), cy + sy * rr + rr * math.sin(math.radians(a0 + 30 * i))) for i in range(4)]
        ri = .5
        inner = [(xi - ri + ri * math.cos(math.radians(90 - 30 * i)), m - ri + ri * math.sin(math.radians(90 - 30 * i))) for i in range(4)]
        return R(x1, b, -1, -1, 0, r) + R(x0, b, 1, -1, 90, r) + R(x0, m, 1, 1, 180, min(r, 1.6)) + inner + R(xi, a, 1, 1, 180, r) + R(x1, a, -1, 1, 270, r)

    vs, fs = [], []
    for t, k, r in LEVELS:
        for x, y in outline(k, r):
            f = min(1, max(0, t - .4) / .5)
            yy = min(max(y, t0), t1)
            z = top(x, yy)
            flat = zf + (zb - zf) * (yy - t0) / (t1 - t0)
            h = flat + (z - flat) * f
            vs.append((x, y, BOTTOM + (h - BOTTOM) * t if t < 1 else z))
    n = len(vs) // len(LEVELS)
    for k in range(len(LEVELS) - 1):
        fs += [(k * n + i, k * n + (i + 1) % n, (k + 1) * n + (i + 1) % n, (k + 1) * n + i) for i in range(n)]
    base = (len(LEVELS) - 1) * n
    if ell:
        fs.append(tuple(range(base, base + n)))
    else:
        ring = vs[base:]
        yc = (t0 + t1) / 2
        hw = max(x for x, _, _ in ring)
        hy = (t1 - t0) / 2
        s = .5
        kx = s if w == 1 else 1 - (1 - s) * min(hy / hw, 1)
        for x, y, _ in ring:
            vs.append((x * kx, yc + (y - yc) * s, top(x * kx, yc + (y - yc) * s)))
        fs += [(base + i, base + (i + 1) % n, base + n + (i + 1) % n, base + n + i) for i in range(n)]
        base += n
        # A strip across the middle
        half_n = n // 2
        for i in range(half_n - 1):
            fs.append((base + i, base + i + 1, base + n - 2 - i, base + n - 1 - i))
    ob = new_obj("Key_" + name, vs, fs, "keydark" if dark else "keylight", True)
    up(ob, (0, 0, 1))
    bm = bmesh.new()
    bm.from_mesh(ob.data)
    bmesh.ops.triangulate(bm, faces=bm.faces, quad_method="SHORT_EDGE")
    bm.to_mesh(ob.data)
    bm.free()
    return ob


CAPS_LED = (3.6, 4.75, 1.35)  # on its key's top, and its radius


def leds():
    out = []
    for name, y0, y1 in L.LEDS:
        x0, x1 = L.LED_X
        cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
        a, b = (x1 - x0) / 2 - .02, (y1 - y0) / 2 - .02
        o = new_obj("LED_" + name, [(-a, -b, 0), (a, -b, 0), (a, b, 0), (-a, b, 0)], [(0, 1, 2, 3)], "led")
        up(o, (0, 0, 1))
        o.location = (cx, cy, -.7)
        out.append(o)
    x, y, r = CAPS_LED
    top = key_top("CAPS_LOCK", 2, 1)
    ring = [(x + r * math.cos(math.tau * i / 14), y + r * math.sin(math.tau * i / 14)) for i in range(14)]
    vs = [(p - x, q - y, top(p, q) + .05 - top(x, y)) for p, q in ring] + [(0, 0, .2)]
    o = new_obj("LED_CapsLock", vs, [(i, (i + 1) % 14, 14) for i in range(14)], "led", True)
    up(o, (0, 0, 1))
    o.location = (x, y, top(x, y))
    out.append(o)
    return out


# ---------------------------------------------------------------- uv

def unwrap(obs):
    bpy.ops.object.select_all(action="DESELECT")
    for o in obs:
        o.select_set(True)
        if not o.data.uv_layers:
            o.data.uv_layers.new(name="UVMap")
    bpy.context.view_layer.objects.active = obs[0]
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.smart_project(angle_limit=math.radians(60), island_margin=0.0, scale_to_bounds=False)
    bpy.ops.uv.select_all(action="SELECT")
    bpy.ops.uv.average_islands_scale()
    bpy.ops.object.mode_set(mode="OBJECT")
    for o in obs:
        scale_islands(o)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.select_all(action="SELECT")
    bpy.ops.uv.pack_islands(rotate=True, rotate_method="AXIS_ALIGNED", scale=True, margin_method="FRACTION", margin=0.0012, shape_method="CONCAVE")
    bpy.ops.object.mode_set(mode="OBJECT")


def scale_islands(o):
    """Give each UV island a density that fits how closely it is looked at."""
    me = o.data
    uv = np.zeros(len(me.loops) * 2)
    me.uv_layers[0].data.foreach_get("uv", uv)
    uv = uv.reshape(-1, 2)
    parent = list(range(len(me.polygons)))

    def find(a):
        while parent[a] != a:
            parent[a] = parent[parent[a]]
            a = parent[a]
        return a

    seen = {}
    for p in me.polygons:
        for li in p.loop_indices:
            k = (p.material_index in (M["logo"], M["label"]), me.loops[li].vertex_index, round(uv[li][0], 5), round(uv[li][1], 5))
            if k in seen:
                parent[find(p.index)] = find(seen[k])
            else:
                seen[k] = p.index
    score = {}
    for p in me.polygons:
        n, m = p.normal, MATS[p.material_index]
        if m in ("keydark", "keylight"):
            f = 1.9 if n.z > 0.75 else 1.2 if n.y < -0.5 and o.name[4:7] == "KP_" else .7
            if o.name in ("Key_SPACE", "Key_INTL_LEFT", "Key_INTL_HASH"):
                f = .8
        elif m == "badge":
            f = 2.6
        elif m in ("logo", "label"):
            f = 2.1
        elif n.y > .8 and o.name == "A1200_Body" and p.center.y > .09 and m == "case" and p.center.z < -.045:
            f = 1.5
        elif m in ("well", "groove"):
            f = .35
        elif m in ("led", "ledwin", "red", "white", "yellow", "brown", "shell", "steel", "blue"):
            f = 1.0
        elif m in ("black", "foot", "pins"):
            f = .6
        elif n.z < -.7:
            f = .6
        else:
            f = 1.0
        s = score.setdefault(find(p.index), {})
        s[f] = s.get(f, 0) + p.area
    best = {k: max(v, key=v.get) for k, v in score.items()}
    for p in me.polygons:
        f = best[find(p.index)]
        for li in p.loop_indices:
            uv[li] *= f
    me.uv_layers[0].data.foreach_set("uv", uv.ravel())


# ---------------------------------------------------------------- stages

def dump(obs):
    """Triangles in UV space, with positions in mm, for make_textures.py."""
    out = {k: [] for k in ("uv", "pos", "nrm", "mat", "obj")}
    for oi, o in enumerate(obs):
        me = o.data
        me.calc_loop_triangles()
        co = np.zeros(len(me.vertices) * 3)
        me.vertices.foreach_get("co", co)
        co = co.reshape(-1, 3) * 1000
        uv = np.zeros(len(me.loops) * 2)
        me.uv_layers[0].data.foreach_get("uv", uv)
        uv = uv.reshape(-1, 2)
        for t in me.loop_triangles:
            out["uv"].append(uv[list(t.loops)])
            out["pos"].append(co[list(t.vertices)])
            out["nrm"].append(t.normal[:])
            out["mat"].append(t.material_index)
            out["obj"].append(oi)
    np.savez(os.path.join(WORK, "tris.npz"), names=[o.name for o in obs], mats=MATS, **{k: np.array(v) for k, v in out.items()})
    return len(out["mat"])


def bake_ao(obs):
    sc = bpy.context.scene
    bpy.ops.object.select_all(action="DESELECT")
    dup = []
    for o in obs:
        d = o.copy()
        d.data = o.data.copy()
        sc.collection.objects.link(d)
        dup.append(d)
        o.hide_render = True
    bpy.context.view_layer.update()
    j = join(dup, "AO")
    img = bpy.data.images.new("ao", 2048, 2048, float_buffer=True)
    mat = bpy.data.materials.new("ao")
    mat.use_nodes = True
    nd = mat.node_tree.nodes.new("ShaderNodeTexImage")
    nd.image = img
    mat.node_tree.nodes.active = nd
    j.data.materials.clear()
    j.data.materials.append(mat)
    j.data.polygons.foreach_set("material_index", [0] * len(j.data.polygons))
    sc.render.engine = "CYCLES"
    sc.cycles.samples = int(os.environ.get("AO_SAMPLES", 96))
    sc.world = sc.world or bpy.data.worlds.new("w")
    sc.world.light_settings.distance = 0.06
    j.select_set(True)
    bpy.context.view_layer.objects.active = j
    bpy.ops.object.bake(type="AO", margin=6)
    a = np.zeros(2048 * 2048 * 4, np.float32)
    img.pixels.foreach_get(a)
    np.save(os.path.join(WORK, "ao.npy"), a.reshape(2048, 2048, 4)[..., 0])
    bpy.data.objects.remove(j)
    for o in obs:
        o.hide_render = False


def stand():
    """From the deck's frame, in mm, to the table's: front edge at y = 0."""
    r = Matrix.Rotation(L.TILT, 4, "X")
    z = -(r @ Vector((0, 0, L.TABLE))).z
    y = -min((r @ Vector(p)).y for p in ((0, L.NOSE, -7.4), (0, -124.2, -9.2)))
    return Matrix.Translation((0, y, z)) @ r


def geo():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.scene.unit_settings.system = "METRIC"
    b, button = body()
    root = bpy.data.objects.new("A1200", None)
    deck = bpy.data.objects.new("Keyboard", None)
    for e in (root, deck):
        bpy.context.collection.objects.link(e)
        e.empty_display_size = 0.05
    T = stand()
    deck.parent = root
    deck.location = T.translation / 1000
    deck.rotation_euler = (L.TILT, 0, 0)
    b.parent = button.parent = deck
    keys = []
    for name, row, u, w, dark, _, _ in L.KEYS:
        k = make_key(name, row, w, dark)
        x, y = L.key_xy(row, u, w)
        k.parent = deck
        k.location = (x / 1000, y / 1000, 0)
        keys.append(k)
    lamps = leds()
    caps = next(k for k in keys if k.name == "Key_CAPS_LOCK")
    for o in lamps:
        o.parent = caps if o.name == "LED_CapsLock" else deck
        o.location /= 1000
    obs = [b, button] + keys + lamps
    for o in obs:
        o.data.transform(Matrix.Scale(0.001, 4))
    unwrap(obs)
    for o in obs:
        bpy.context.view_layer.objects.active = o
        m = o.modifiers.new("wn", "WEIGHTED_NORMAL")
        m.keep_sharp, m.weight = True, 80
        bpy.ops.object.modifier_apply(modifier="wn")
    bpy.context.view_layer.update()
    n = dump(obs)
    ntk = sum(len(k.data.loop_triangles) for k in keys)
    print("TRIS", n, "keys", ntk, "body", n - ntk)
    bake_ao(obs)
    # The case itself goes level
    for o in (b, button):
        o.data.transform(deck.matrix_basis)
        o.parent = root
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(WORK, "geo.blend"))


LED_COLOR = {"LED_Power": (.5, 1.0, .02), "LED_Floppy": (1.0, .42, .01), "LED_HardDisk": (1.0, .42, .01), "LED_CapsLock": (1.0, .05, .02)}


def material():
    mat = bpy.data.materials.new("A1200")
    mat.use_backface_culling = True
    mat.use_nodes = True
    nt = mat.node_tree
    bsdf = nt.nodes["Principled BSDF"]

    def tex(name, cs):
        nd = nt.nodes.new("ShaderNodeTexImage")
        nd.image = bpy.data.images.load(os.path.join(HERE, "textures", name))
        nd.image.colorspace_settings.name = cs
        return nd

    nt.links.new(tex("a1200_basecolor.png", "sRGB").outputs[0], bsdf.inputs["Base Color"])
    orm = tex("a1200_orm.png", "Non-Color")
    sep = nt.nodes.new("ShaderNodeSeparateColor")
    nt.links.new(orm.outputs[0], sep.inputs[0])
    nt.links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
    nt.links.new(sep.outputs["Blue"], bsdf.inputs["Metallic"])
    nm = nt.nodes.new("ShaderNodeNormalMap")
    nt.links.new(tex("a1200_normal.png", "Non-Color").outputs[0], nm.inputs["Color"])
    nt.links.new(nm.outputs[0], bsdf.inputs["Normal"])
    grp = bpy.data.node_groups.new("glTF Material Output", "ShaderNodeTree")
    grp.interface.new_socket("Occlusion", in_out="INPUT", socket_type="NodeSocketFloat")
    g = nt.nodes.new("ShaderNodeGroup")
    g.node_tree = grp
    nt.links.new(sep.outputs["Red"], g.inputs["Occlusion"])
    return mat


def final():
    bpy.ops.wm.open_mainfile(filepath=os.path.join(WORK, "geo.blend"))
    mat = material()
    root = bpy.data.objects["A1200"]
    obs = [o for o in bpy.data.objects if o.type == "MESH"]
    lamps = {}
    for o in obs:
        m = mat
        if o.name in LED_COLOR:
            m = lamps[o.name] = mat.copy()
            m.name = o.name
            b = m.node_tree.nodes["Principled BSDF"]
            b.inputs["Emission Color"].default_value = (*LED_COLOR[o.name], 1)
            b.inputs["Emission Strength"].default_value = float(o.name == "LED_Power")
        o.data.materials.clear()
        o.data.materials.append(m)
        o.data.polygons.foreach_set("material_index", [0] * len(o.data.polygons))
    bpy.ops.outliner.orphans_purge(do_recursive=True)
    path = os.path.join(HERE, "a1200.glb")
    bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", export_tangents=True, export_animations=False, export_yup=True,
                              export_image_format="AUTO", export_cameras=False, export_lights=False)
    note_colors(path)
    # A switch for each LED, and a ripple over the keyboard, only in the .blend
    for name, m in lamps.items():
        root[name] = name == "LED_Power"
        d = m.node_tree.driver_add('nodes["Principled BSDF"].inputs["Emission Strength"].default_value').driver
        d.type = "SCRIPTED"
        v = d.variables.new()
        v.name = "on"
        v.targets[0].id = root
        v.targets[0].data_path = f'["{name}"]'
        d.expression = "on * 3"
    keys = sorted((o for o in obs if o.name.startswith("Key_")), key=lambda o: (o.location.x, -o.location.y))
    for i, k in enumerate(keys):
        for f, z in ((1, 0), (10 + i * 2, 0), (13 + i * 2, -L.TRAVEL / 1000), (19 + i * 2, 0)):
            k.location.z = z
            k.keyframe_insert("location", index=2, frame=f)
        k.animation_data.action.name = "KeyPress_Demo_" + k.name[4:]
        k.location.z = 0
    bpy.context.scene.frame_end = 30 + 2 * len(keys)
    bpy.context.scene.frame_set(1)
    path = os.path.join(HERE, "a1200.blend")
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=path)
    bpy.ops.file.make_paths_relative()
    bpy.ops.wm.save_as_mainfile(filepath=path)


def note_colors(path):
    """An LED that is off has no emissiveFactor: say what it is when on. And
    let the materials share their textures."""
    data = open(path, "rb").read()
    n = struct.unpack_from("<I", data, 12)[0]
    doc = json.loads(data[20:20 + n])
    for m in doc["materials"]:
        if m["name"] in LED_COLOR:
            m["extras"] = {"emissive_on": LED_COLOR[m["name"]]}
    first = {}
    for m in doc["materials"]:
        for t in (m["normalTexture"], m["occlusionTexture"], *m["pbrMetallicRoughness"].values()):
            if isinstance(t, dict):
                t["index"] = first.setdefault(doc["textures"][t["index"]]["source"], t["index"])
    keep = sorted(first.values())
    assert keep == list(range(len(keep)))
    doc["textures"] = doc["textures"][:len(keep)]
    js = json.dumps(doc, separators=(",", ":")).encode()
    js += b" " * (-len(js) % 4)
    rest = data[20 + n:]
    with open(path, "wb") as f:
        f.write(struct.pack("<4sII", b"glTF", 2, 20 + len(js) + len(rest)) + struct.pack("<I4s", len(js), b"JSON") + js + rest)


if __name__ == "__main__":
    {"geo": geo, "final": final}[STAGE]()
