"""Build the Atari 1040STF. Run through build.sh:
  blender -b --python-exit-code 1 -P build_atarist.py -- geo|final <workdir> [noao]"""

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
sys.dont_write_bytecode = True
import layout as L

STAGE, WORK = sys.argv[sys.argv.index("--") + 1:][:2]
MATS = "case well vent slat black dsub key fkey led rubber button rocker".split()
M = {n: i for i, n in enumerate(MATS)}
KEYPLANE = Matrix.Translation((0, 0, L.ZK)) @ Matrix.Rotation(L.KB_TILT, 4, "X")
LEDGE = Matrix.Translation((0, L.RIDGE_Y, L.LEDGE_Z)) @ Matrix.Rotation(L.LEDGE_TILT, 4, "X")


def new_obj(name, verts, faces, mat, smooth=False, recalc=True):
    me = bpy.data.meshes.new(name)
    me.from_pydata([tuple(v) for v in verts], [], faces)
    for n in MATS:
        me.materials.append(bpy.data.materials.get(n) or bpy.data.materials.new(n))
    ids = mat if isinstance(mat, (list, tuple)) else [M[mat]] * len(faces)
    me.polygons.foreach_set("material_index", ids)
    me.polygons.foreach_set("use_smooth", [smooth] * len(faces))
    ob = bpy.data.objects.new(name, me)
    bpy.context.collection.objects.link(ob)
    if not recalc:
        return ob
    bm = bmesh.new()
    bm.from_mesh(me)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(me)
    bm.free()
    return ob


def prism(name, poly, a, b, axis, mat, xf=None, smooth=False, cap0=True):
    """Extrude a 2D polygon from a to b along an axis; the 2D axes are the
    other two in x, y, z order."""
    n = len(poly)
    vs = []
    for t in (a, b):
        for p, q in poly:
            v = {"x": (t, p, q), "y": (p, t, q), "z": (p, q, t)}[axis]
            vs.append(xf @ Vector(v) if xf else Vector(v))
    fs = [(i, (i + 1) % n, n + (i + 1) % n, n + i) for i in range(n)]
    fs.append(tuple(range(n, 2 * n)))
    if cap0:
        fs.append(tuple(range(n)))
    ob = new_obj(name, vs, fs, mat)
    if smooth:
        for i in range(n):
            ob.data.polygons[i].use_smooth = True
    return ob


def rect(x0, x1, y0, y1):
    return [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]


def rrect(x0, x1, y0, y1, r, seg=4):
    rs = r if isinstance(r, tuple) else (r,) * 4
    out = []
    for (cx, cy, a), r in zip(((x1, y1, 0), (x0, y1, 90), (x0, y0, 180), (x1, y0, 270)), rs):
        sx = -1 if cx == x1 else 1
        sy = -1 if cy == y1 else 1
        if r == 0:
            out.append((cx, cy))
            continue
        for i in range(seg + 1):
            t = math.radians(a + 90 * i / seg)
            out.append((cx + sx * r + r * math.cos(t), cy + sy * r + r * math.sin(t)))
    return out


def circle(cx, cy, r, seg=20, a0=0.0):
    return [(cx + r * math.cos(a0 + 2 * math.pi * i / seg), cy + r * math.sin(a0 + 2 * math.pi * i / seg)) for i in range(seg)]


def join(obs, name):
    bpy.ops.object.select_all(action="DESELECT")
    for o in obs:
        o.select_set(True)
    bpy.context.view_layer.objects.active = obs[0]
    if len(obs) > 1:
        bpy.ops.object.join()
    obs[0].name = obs[0].data.name = name
    return obs[0]


def boolean(ob, cutter, op):
    m = ob.modifiers.new("b", "BOOLEAN")
    m.operation, m.object, m.solver, m.use_self = op, cutter, "EXACT", False
    m.material_mode = "INDEX"
    bpy.ops.object.select_all(action="DESELECT")
    bpy.context.view_layer.objects.active = ob
    ob.select_set(True)
    bpy.ops.object.modifier_apply(modifier=m.name)
    bpy.data.objects.remove(cutter)



def inward(P):
    out = []
    n = len(P)
    for i in range(n):
        a, b = (P[i] - P[i - 1]).normalized(), (P[(i + 1) % n] - P[i]).normalized()
        na, nb = Vector((a.y, -a.x)), Vector((b.y, -b.x))
        m = (na + nb).normalized()
        out.append(m / max(m.dot(na), 0.5))
    return out




# ---------------------------------------------------------------- case

def face(vs, want):
    """The loop turned so that its normal points along `want`."""
    n = (Vector(vs[1]) - Vector(vs[0])).cross(Vector(vs[2]) - Vector(vs[0]))
    if n.length < 1e-9 and len(vs) > 3:
        n = (Vector(vs[2]) - Vector(vs[0])).cross(Vector(vs[3]) - Vector(vs[0]))
    return list(vs) if n.dot(Vector(want)) >= 0 else list(vs)[::-1]


def soup(name, faces, mats):
    """A mesh from loops of points, welded."""
    vs, fs, idx = [], [], {}
    for loop in faces:
        f = []
        for p in loop:
            k = tuple(round(c, 4) for c in p)
            if k not in idx:
                idx[k] = len(vs)
                vs.append(p)
            if idx[k] not in f:
                f.append(idx[k])
        fs.append(f)
    keep = [i for i, f in enumerate(fs) if len(f) >= 3]
    return new_obj(name, vs, [fs[i] for i in keep], [M[mats[i]] for i in keep], recalc=False)


def clip(poly, a, b, c):
    """The part of a convex polygon where a x + b y <= c."""
    out = []
    for i, p in enumerate(poly):
        q = poly[(i + 1) % len(poly)]
        dp, dq = a * p[0] + b * p[1] - c, a * q[0] + b * q[1] - c
        if dp <= 0:
            out.append(p)
        if (dp < 0) != (dq < 0) and dp != dq and dp != 0 and dq != 0:
            t = dp / (dp - dq)
            out.append((p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t))
    return out


def top_at(y):
    pts = L.ROUND
    if y <= pts[0][0]:
        return pts[0][1]
    for (y0, z0), (y1, z1) in zip(pts, pts[1:]):
        if y <= y1 + 1e-9:
            return z0 + (z1 - z0) * (y - y0) / (y1 - y0)
    return pts[-1][1]


def vents():
    """The slats of the rear box: each a face falling to the right and front, and an upright face up to the next."""
    xa, xb, yf = L.VENT
    yr, P, D = L.DEPTH, L.VENT_PITCH, L.VENT_DEPTH
    R = [(xa, yf), (xb, yf), (xb, yr), (xa, yr)]
    cuts = [yf] + [p[0] for p in L.ROUND]
    fs, ms = [], []
    c = xa - yr - (xa - yr) % P - P
    while c < xb - yf:
        z = lambda p: top_at(p[1]) - D * min(max((p[0] - p[1] - c) / P, 0), 1)
        for y0, y1 in zip(cuts, cuts[1:]):
            band = clip(clip(clip(clip(R, -1, 1, -c), 1, -1, c + P), 0, 1, y1), 0, -1, -y0)
            if len(band) < 3:
                continue
            fs.append(face([(p[0], p[1], z(p)) for p in band], (0, 0, 1)))
            ms.append("slat")
            e = [p for p in band if abs(p[0] - p[1] - c - P) < 1e-6]
            if len(e) == 2 and (Vector(e[0]) - Vector(e[1])).length > .05:
                fs.append(face([(e[0][0], e[0][1], top_at(e[0][1]) - D), (e[0][0], e[0][1], top_at(e[0][1])),
                                (e[1][0], e[1][1], top_at(e[1][1])), (e[1][0], e[1][1], top_at(e[1][1]) - D)], (-1, 1, 0)))
                ms.append("slat")
            e = sorted(p for p in band if abs(p[1] - yr) < 1e-6)
            if y1 == yr and len(e) == 2 and e[1][0] - e[0][0] > .05:
                low = top_at(yr) - D
                fs.append(face([(e[0][0], yr, low), (e[1][0], yr, low), (e[1][0], yr, z(e[1])), (e[0][0], yr, z(e[0]))], (0, 1, 0)))
                ms.append("case")
        c += P
    return soup("e", fs, ms)


def xprism(poly, hw, mat="case", r=0.0):
    """A part swept across, its ends rounded by r where they meet its other faces."""
    ob = prism("p", poly, -hw, hw, "x", mat)
    if r:
        bm = bmesh.new()
        bm.from_mesh(ob.data)
        es = [e for e in bm.edges if abs(e.verts[0].co.x - e.verts[1].co.x) < 1e-6]
        bmesh.ops.bevel(bm, geom=es, offset=r, offset_type="OFFSET", segments=4, profile=.5, affect="EDGES", clamp_overlap=False)
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        bm.to_mesh(ob.data)
        bm.free()
    return ob


def shell():
    ob = xprism(L.TRAY, L.TRAY_HW, r=1.0)
    a, b = L.GROOVE
    parts = [xprism(L.SLAB, L.KB_HW, r=L.END_R), xprism(L.CHEEK, L.HW, r=1.8), xprism(L.BOX, L.HW, r=L.END_R),
             prism("p", rect(a - 2, b + 2, 30, L.GROOVE_Z), -L.HW + 3.0, L.HW - 3.0, "x", "case")]
    for p in parts:
        boolean(ob, p, "UNION")
        print("UNION", len(ob.data.polygons), [round(max(v.co[i] for v in ob.data.vertices) - min(v.co[i] for v in ob.data.vertices)) for i in range(3)])
    bm = bmesh.new()
    bm.from_mesh(ob.data)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=0.002)
    bm.to_mesh(ob.data)
    bm.free()
    return ob


def para(x0, x1, u0, u1, sh, m=0.0):
    """A parallelogram whose upper edge is shifted right by sh, grown by m."""
    k = sh / (u1 - u0)
    d = m * math.hypot(1, k)
    return [(x0 - d - m * k, u0 - m), (x1 + d - m * k, u0 - m), (x1 + d + sh + m * k, u1 + m), (x0 - d + sh + m * k, u1 + m)]


def button_outline(m=0.0):
    y0, y1, z0, z1, sh = L.BUTTON
    return para(y0, y1, z0, z1, sh, m)


def bezel(m=0.0):
    """The drive's recess: the long bar round the slot and the taller middle with the finger scoop, grown by m."""
    a0, a1, c0, c1, _ = L.SLOT_RIM
    b0, b1, d0, d1 = L.SCOOP[:4]
    p = [(a0 - m, c0 - m), (b0 - m, c0 - m), (b0 - m, d0 - m), (b1 + m, d0 - m), (b1 + m, c0 - m), (a1 + m, c0 - m),
         (a1 + m, c1 + m), (b1 + m, c1 + m), (b1 + m, d1 + m), (b0 - m, d1 + m), (b0 - m, c1 + m), (a0 - m, c1 + m)]
    return L.fillet(p, {i: 1.5 + (m if i in (0, 2, 3, 5, 6, 8, 9, 11) else -m) for i in range(12)})


def cutters():
    one, two, three, four = [], [], [], []
    for w in L.WELLS:
        one.append(prism("c", w, L.WELL_FLOOR, 30, "z", "well", xf=KEYPLANE))
    u0, u1 = L.F_U
    one.append(prism("c", para(L.F_X0 - L.F_GAP / 2, L.F_X0 + 10 * L.F_PITCH - L.F_GAP / 2, u0, u1, L.F_SHEAR, L.F_GAP / 2), L.F_FLOOR, 8, "z", "well", xf=LEDGE))
    xa, xb, yf = L.VENT
    D = L.VENT_DEPTH
    (y1, z1), (y2, z2) = L.ROUND[-2:]
    one.append(prism("c", [(yf, L.H - D)] + [(y, z - D) for y, z in L.ROUND[:-1]] + [(y2 + 2, z2 - D + 2 * (z2 - z1) / (y2 - y1)), (y2 + 2, L.H + 2), (yf, L.H + 2)],
                     xa, xb, "x", "vent"))
    y0, y1, zt, dp = L.PORTS_L
    one.append(prism("c", rect(y0 + .013, y1 - .017, -1.03, zt + .011), -L.HW - 1.07, -L.HW + dp + .009, "x", "case"))
    one.append(prism("c", bezel(L.BEZEL_STEP[0]), L.HW - L.BEZEL_STEP[1], L.HW + 1, "x", "case"))
    two.append(prism("c", bezel(), L.HW - L.SLOT_RIM[4], L.HW + 1, "x", "case"))
    one.append(prism("c", button_outline(.5), L.HW - L.BUTTON_HOLE, L.HW + 1, "x", "well"))
    # rear
    ry = L.REAR_Y
    for x, z, w, _ in L.DSUB:
        h = L.DSUB_H / 2
        one.append(prism("c", rect(x - w / 2, x + w / 2, z - h, z + h), ry - 1.2, ry + 1, "y", "dsub"))
    for x, z, r, _ in L.DIN:
        one.append(prism("c", circle(x, z, r, 16), ry - 2.0, ry + 1, "y", "black"))
    for a, b, c, d in (L.SWITCH, L.INLET):
        one.append(prism("c", rect(a, b, c, d), ry - (12 if (a, b, c, d) == L.INLET else 4), ry + 1, "y", "black"))
    # inside the first set's
    y0, y1, z0, z1, d0, d1 = L.SCOOP
    s0, s1 = L.SLOT_Z
    X = L.HW
    rim = L.SLOT_RIM[4]
    dish = [(X - rim - (d1 - rim) * math.sin(math.pi / 2 * i / 6), z0 + .6 + (s0 - z0 - .6) * i / 6) for i in range(7)]
    three.append(prism("c", [(X - rim + .1, z0 + .6)] + dish + [(X - d0, s1), (X - d0, z1 - .6), (X - rim + .1, z1 - .6)], y0 + .6, y1 - .6, "y", "case"))
    wall = -L.HW + L.PORTS_L[3]
    for y, z in L.MIDI[:2]:
        two.append(prism("c", circle(y, z, L.MIDI[2], 16), wall - .01, wall + 2.5, "x", "black"))
    y0, y1, z0, z1, dp = L.CART
    two.append(prism("c", rect(y0, y1, z0, z1), wall - .01, wall + dp, "x", "black"))
    four.append(prism("c", rrect(*L.SLOT_Y, *L.SLOT_Z, 1.2, 2), X - rim - L.SLOT_DEPTH, X - rim + .5, "x", "black"))
    return [join(g, "cut") for g in (one, two, three, four)]


def clean(ob):
    bm = bmesh.new()
    bm.from_mesh(ob.data)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=0.02)
    bmesh.ops.dissolve_degenerate(bm, dist=0.02, edges=bm.edges)
    bmesh.ops.dissolve_limit(bm, angle_limit=math.radians(0.4), verts=bm.verts, edges=bm.edges, delimit={"MATERIAL"})
    bmesh.ops.triangulate(bm, faces=bm.faces, ngon_method="BEAUTY")
    bm.to_mesh(ob.data)
    bm.free()


def body():
    ob = shell()
    for c in cutters():
        boolean(ob, c, "DIFFERENCE")
        print("CUT", len(ob.data.polygons))
        assert len(ob.data.polygons) > 400, "a boolean lost the case"
    clean(ob)
    ex = [ob, vents()]
    ry = L.REAR_Y
    a, b, c, d = L.SWITCH
    vs = [(a + 1, ry - 3.9, c + 1), (b - 1, ry - 3.9, c + 1), (b - 1, ry - 3.9, d - 1), (a + 1, ry - 3.9, d - 1),
          (a + 1, ry + 1.2, c + 1), (b - 1, ry - 0.6, c + 1), (b - 1, ry - 0.6, d - 1), (a + 1, ry + 1.2, d - 1)]
    ex.append(new_obj("e", vs, [(4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)], "rocker"))
    a, b, c, d = L.RESET
    ex.append(prism("e", rect(a, b, c, d), ry - .1, ry + 1.6, "y", "button", cap0=False))
    for x, y in L.FEET:
        ex.append(prism("e", circle(x, y, L.FOOT_R, 12), L.BOTTOM_Z + 0.3, 0.0, "z", "rubber", smooth=True, cap0=False))
    ob = join(ex, "AtariST_Body")
    me = ob.data
    bm = bmesh.new()
    bm.from_mesh(me)
    bmesh.ops.triangulate(bm, faces=bm.faces)
    bm.to_mesh(me)
    bm.free()
    me.polygons.foreach_set("use_smooth", [True] * len(me.polygons))
    me.set_sharp_from_angle(angle=math.radians(32))
    return ob


def eject():
    q = button_outline()
    cy, cz = sum(p[0] for p in q) / 4, sum(p[1] for p in q) / 4
    o = prism("Button_Eject", [(y - cy, z - cz) for y, z in q], -L.BUTTON_LEN, 0.0, "x", "button", cap0=False)
    o.location = (L.HW + L.BUTTON_OUT, cy, cz)
    return finish_key(o, 30)


def flap():
    (y0, y1), (z0, z1) = L.SLOT_Y, L.SLOT_Z
    x = L.HW - L.SLOT_RIM[4] - L.FLAP
    o = new_obj("Drive_Flap", [(x, y0 + .05, z0 + .05), (x, y1 - .05, z0 + .05), (x, y1 - .05, z1 - .05), (x, y0 + .05, z1 - .05)], [(0, 1, 2), (0, 2, 3)], "button", recalc=False)
    assert o.data.polygons[0].normal.x > .9
    return o


def leds():
    out = []
    for name, (x, v, ln, wd), h in (("LED_Power", L.LED_POWER, 1.5), ("LED_Floppy", L.LED_FLOPPY, 0.0)):
        a, b = ln / 2, wd / 2
        o = new_obj(name, [(-a - .5, -b, 0), (a - .5, -b, 0), (a + .5, b, 0), (-a + .5, b, 0)], [(0, 1, 2, 3)], "led", recalc=False)
        o.location = (x, v, h + .12)
        out.append(o)
    return out


# ---------------------------------------------------------------- keys

def finish_key(ob, angle=40):
    bm = bmesh.new()
    bm.from_mesh(ob.data)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bmesh.ops.triangulate(bm, faces=bm.faces, quad_method="SHORT_EDGE")
    bm.to_mesh(ob.data)
    bm.free()
    ob.data.set_sharp_from_angle(angle=math.radians(angle))
    return ob


def ring(poly, ins, c):
    """An outline of upright and level edges, each moved in by ins(nx, ny) of its outward normal, its convex corners cut by c."""
    n = len(poly)
    nr = []
    for i in range(n):
        p, q = poly[i], poly[(i + 1) % n]
        dx, dy = q[0] - p[0], q[1] - p[1]
        ln = math.hypot(dx, dy)
        nr.append((dy / ln, -dx / ln))
    out = []
    for i in range(n):
        a, b = nr[i - 1], nr[i]
        da, db = ins(*a), ins(*b)
        x, y = poly[i][0] - a[0] * da - b[0] * db, poly[i][1] - a[1] * da - b[1] * db
        convex = a[0] * b[1] - a[1] * b[0] > 0
        if convex and c > 0:
            out += [(x + a[1] * c, y - a[0] * c), (x - b[1] * c, y + b[0] * c)]
        else:
            out += [(x, y), (x, y)]
    return out


def make_key(name, row, outline):
    T = L.KEY_TOP + L.ROW_LIFT[row]
    tl = math.tan(math.radians(L.ROW_TILT[row])) if (max(p[1] for p in outline) - min(p[1] for p in outline)) < 1.5 * L.U else 0.0
    tx, f, b = 2.7, 3.6, 1.5
    cv = (max(p[1] for p in outline) + min(p[1] for p in outline)) / 2 + (f - b) / 2

    def top(extra, drop, c):
        ins = lambda nx, ny: (tx if abs(nx) > .5 else f if ny < 0 else b) + extra
        return [(x, v, T + (v - cv) * tl - drop) for x, v in ring(outline, ins, c)]

    flat = lambda nx, ny: 0.0
    rings = [[(x, v, L.KEY_SKIRT) for x, v in ring(outline, flat, .8)], [(x, v, 2.0) for x, v in ring(outline, flat, .8)],
             top(-1.15, 1.6, 1.6), top(-.42, .5, 1.45), top(0, 0, 1.3)]
    n = len(rings[0])
    vs = [p for r in rings for p in r]
    fs = []
    for k in range(len(rings) - 1):
        fs += [(k * n + i, k * n + (i + 1) % n, (k + 1) * n + (i + 1) % n, (k + 1) * n + i) for i in range(n)]
    base = (len(rings) - 1) * n
    fs.append(tuple(base + i for i in range(n)))
    ob = new_obj("Key_" + name, vs, fs, "key", True, recalc=False)
    bm = bmesh.new()
    bm.from_mesh(ob.data)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=0.001)
    bm.to_mesh(ob.data)
    bm.free()
    return finish_key(ob)


def make_fkey(name):
    u0, u1 = L.F_U
    h = (u1 - u0) / 2
    rnd = lambda q, m: L.fillet(q, {0: L.F_ROUND + m})
    q = rnd(para(-L.F_W / 2 - L.F_SHEAR / 2, L.F_W / 2 - L.F_SHEAR / 2, -h, h, L.F_SHEAR), 0)
    qi = rnd(para(-L.F_W / 2 - L.F_SHEAR / 2, L.F_W / 2 - L.F_SHEAR / 2, -h, h, L.F_SHEAR, -.35), -.35)
    n = len(q)
    assert len(qi) == n
    vs = [(x, u, L.F_BOTTOM) for x, u in q] + [(x, u, L.F_TOP - .35) for x, u in q] + [(x, u, L.F_TOP) for x, u in qi]
    fs = [(k * n + i, k * n + (i + 1) % n, (k + 1) * n + (i + 1) % n, (k + 1) * n + i) for k in range(2) for i in range(n)] + [tuple(range(2 * n, 3 * n))]
    return finish_key(new_obj("Key_" + name, vs, fs, "fkey", True), 30)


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
    bpy.ops.uv.pack_islands(rotate=True, rotate_method="AXIS_ALIGNED", scale=True, margin_method="FRACTION", margin=0.0014, shape_method="CONCAVE")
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
            k = (me.loops[li].vertex_index, round(uv[li][0], 5), round(uv[li][1], 5))
            if k in seen:
                parent[find(p.index)] = find(seen[k])
            else:
                seen[k] = p.index
    score = {}
    for p in me.polygons:
        n, m, z = p.normal, MATS[p.material_index], p.center.z
        if m in ("key", "fkey"):
            f = 2.3 if n.z > 0.75 else 0.7
        elif m in ("well", "vent"):
            f = 0.4
        elif m == "slat":
            f = 0.8
        elif m in ("black", "dsub", "led", "rubber", "button", "rocker"):
            f = 1.0
        elif n.z < -0.7 and z < 0.01:
            f = 0.5
        elif n.z > 0.9 and 0.121 < p.center.y < 0.161:
            f = 2.0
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
        nv = len(me.vertices)
        co = np.zeros(nv * 3)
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
    sc.cycles.samples = 96
    sc.world = sc.world or bpy.data.worlds.new("w")
    sc.world.light_settings.distance = 0.03
    j.select_set(True)
    bpy.context.view_layer.objects.active = j
    bpy.ops.object.bake(type="AO", margin=6)
    a = np.zeros(2048 * 2048 * 4, np.float32)
    img.pixels.foreach_get(a)
    np.save(os.path.join(WORK, "ao.npy"), a.reshape(2048, 2048, 4)[..., 0])
    bpy.data.objects.remove(j)
    for o in obs:
        o.hide_render = False



LED_COLOR = {"LED_Power": (.25, 1.0, .05), "LED_Floppy": (1.0, .08, .02)}


def material():
    mat = bpy.data.materials.new("AtariST")
    mat.use_backface_culling = True
    mat.use_nodes = True
    nt = mat.node_tree
    bsdf = nt.nodes["Principled BSDF"]

    def tex(name, cs):
        nd = nt.nodes.new("ShaderNodeTexImage")
        nd.image = bpy.data.images.load(os.path.join(HERE, "textures", name))
        nd.image.colorspace_settings.name = cs
        return nd

    nt.links.new(tex("atarist_basecolor.png", "sRGB").outputs[0], bsdf.inputs["Base Color"])
    orm = tex("atarist_orm.png", "Non-Color")
    sep = nt.nodes.new("ShaderNodeSeparateColor")
    nt.links.new(orm.outputs[0], sep.inputs[0])
    nt.links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
    nt.links.new(sep.outputs["Blue"], bsdf.inputs["Metallic"])
    nm = nt.nodes.new("ShaderNodeNormalMap")
    nt.links.new(tex("atarist_normal.png", "Non-Color").outputs[0], nm.inputs["Color"])
    nt.links.new(nm.outputs[0], bsdf.inputs["Normal"])
    grp = bpy.data.node_groups.new("glTF Material Output", "ShaderNodeTree")
    grp.interface.new_socket("Occlusion", in_out="INPUT", socket_type="NodeSocketFloat")
    g = nt.nodes.new("ShaderNodeGroup")
    g.node_tree = grp
    nt.links.new(sep.outputs["Red"], g.inputs["Occlusion"])
    return mat


def empty(name, parent, m=None):
    e = bpy.data.objects.new(name, None)
    bpy.context.collection.objects.link(e)
    e.empty_display_size = 0.05
    if parent:
        e.parent = parent
    if m is not None:
        e.location = m.to_translation() / 1000
        e.rotation_euler = m.to_euler()
    return e


def geo():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.scene.unit_settings.system = "METRIC"
    b = body()
    btn = eject()
    root = empty("AtariST", None)
    kb = empty("Keyboard", root, KEYPLANE)
    fn = empty("Function", root, LEDGE)
    b.parent = btn.parent = root
    btn.location = btn.location / 1000
    power, floppy = leds()
    power.parent, floppy.parent = kb, fn
    keys = []
    for name, row, x, v, outline in L.KEYS:
        k = make_key(name, row, outline)
        k.parent = kb
        k.location = (x / 1000, v / 1000, 0)
        keys.append(k)
    for name, x, u in L.FKEYS:
        k = make_fkey(name)
        k.parent = fn
        k.location = (x / 1000, u / 1000, 0)
        keys.append(k)
    for o in (power, floppy):
        o.location = o.location / 1000
    fl = flap()
    fl.parent = root
    obs = [b, btn, fl, power, floppy] + keys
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
    if "noao" in sys.argv:
        np.save(os.path.join(WORK, "ao.npy"), np.ones((2048, 2048), np.float32))
    else:
        bake_ao(obs)
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(WORK, "geo.blend"))


def final():
    bpy.ops.wm.open_mainfile(filepath=os.path.join(WORK, "geo.blend"))
    mat = material()
    root = bpy.data.objects["AtariST"]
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
    path = os.path.join(HERE, "atarist.glb")
    bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", export_tangents=True, export_animations=False, export_yup=True,
                              export_image_format="AUTO", export_cameras=False, export_lights=False)
    note_colors(path)
    # A switch for each LED and a ripple over the keys, only in the .blend
    for name, m in lamps.items():
        root[name] = name == "LED_Power"
        d = m.node_tree.driver_add('nodes["Principled BSDF"].inputs["Emission Strength"].default_value').driver
        d.type = "SCRIPTED"
        v = d.variables.new()
        v.name = "on"
        v.targets[0].id = root
        v.targets[0].data_path = f'["{name}"]'
        d.expression = "on * 3"
    keys = sorted((o for o in obs if o.name.startswith("Key_")), key=lambda o: (o.parent.name, o.location.x, -o.location.y))
    for i, k in enumerate(keys):
        z = k.location.z
        t = (L.F_TRAVEL if k.parent.name == "Function" else L.TRAVEL) / 1000
        for f, d in ((1, 0), (10 + i * 2, 0), (13 + i * 2, -t), (19 + i * 2, 0)):
            k.location.z = z + d
            k.keyframe_insert("location", index=2, frame=f)
        k.animation_data.action.name = "KeyPress_Demo_" + k.name[4:]
        k.location.z = z
    bpy.context.scene.frame_end = 30 + 2 * len(keys)
    bpy.context.scene.frame_set(1)
    path = os.path.join(HERE, "atarist.blend")
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=path)
    bpy.ops.file.make_paths_relative()
    bpy.ops.wm.save_as_mainfile(filepath=path)


def note_colors(path):
    """An LED that is off has no emissiveFactor: say what it is when on. And let the materials share their textures."""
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


{"geo": geo, "final": final}[STAGE]()
