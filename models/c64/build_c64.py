"""Build the C64. Run through build.sh:
  blender -b --python-exit-code 1 -P build_c64.py -- geo|final <workdir>"""

import math
import os
import sys

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import layout as L

STAGE, WORK = sys.argv[sys.argv.index("--") + 1:][:2]
MATS = ("case well panel black metal gold pcb badge pill led rubber keydark keygrey brown").split()
M = {n: i for i, n in enumerate(MATS)}


def new_obj(name, verts, faces, mat, smooth=False):
    me = bpy.data.meshes.new(name)
    me.from_pydata([tuple(v) for v in verts], [], faces)
    for n in MATS:
        me.materials.append(bpy.data.materials.get(n) or bpy.data.materials.new(n))
    ids = mat if isinstance(mat, (list, tuple)) else [M[mat]] * len(faces)
    me.polygons.foreach_set("material_index", ids)
    me.polygons.foreach_set("use_smooth", [smooth] * len(faces))
    ob = bpy.data.objects.new(name, me)
    bpy.context.collection.objects.link(ob)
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


def stadium(b, grow=0.0, seg=10):
    x0, x1, cy, h = b
    return rrect(x0 - grow, x1 + grow, cy - h - grow, cy + h + grow, h + grow - 1e-3, seg)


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
    m.operation, m.object, m.solver, m.use_self = op, cutter, "EXACT", True
    m.material_mode = "INDEX"
    bpy.ops.object.select_all(action="DESELECT")
    bpy.context.view_layer.objects.active = ob
    ob.select_set(True)
    bpy.ops.object.modifier_apply(modifier=m.name)
    bpy.data.objects.remove(cutter)


# ---------------------------------------------------------------- case

def shell():
    y1 = 138.0
    prof = [(30, 1), (17, 1.3), (11, 3.2), (6.5, 7), (3.2, 12.5), (1.2, 19), (0.2, 25), (0, 28),
            (-0.6, 34), (-0.3, 39), (1.2, 43.2), (3.6, 46.8), (7, 49.8), (11.6, 52.0),
            (17.9, L.plate_z(17.9)), (y1, L.plate_z(y1)), (145, 71.7), (152, 72.1), (188, 72.1),
            (192.4, 71.0), (195.5, 68.4), (197.4, 64.5), (199.0, 57), (203.3, 30), (203.3, 28),
            (203, 20), (202.2, 13), (200.4, 8), (197, 4.2), (191, 1.8), (184, 1)]
    P = [Vector(p) for p in prof]
    n = len(P)
    nrm = []
    for i in range(n):
        a, b = (P[i] - P[i - 1]).normalized(), (P[(i + 1) % n] - P[i]).normalized()
        na, nb = Vector((a.y, -a.x)), Vector((b.y, -b.x))
        m = (na + nb).normalized()
        nrm.append(-m / max(m.dot(na), 0.5))
    R, seg = 5.0, 5
    secs = []
    for i in range(seg + 1):
        t = math.pi / 2 * i / seg
        secs.append((203.2 - R + R * math.cos(t), R * (1 - math.sin(t))))
    secs = [(-x, d) for x, d in secs] + [(x, d) for x, d in reversed(secs)]
    vs, fs = [], []
    for x, d in secs:
        for p, m in zip(P, nrm):
            q = p - m * d if (p - m * d - Vector((100, 35))).length < (p + m * d - Vector((100, 35))).length else p + m * d
            vs.append((x * (1 - 0.00022 * max(0, q.y - L.SEAM_Z)), q.x, q.y))
    for s in range(len(secs) - 1):
        for i in range(n):
            fs.append((s * n + i, s * n + (i + 1) % n, (s + 1) * n + (i + 1) % n, (s + 1) * n + i))
    fs.append(tuple(range(n)))
    fs.append(tuple(range((len(secs) - 1) * n, len(secs) * n)))
    return new_obj("C64_Body", vs, fs, "case", True)


def plate_xf():
    return Matrix.Translation((0, L.PLATE_Y, L.PLATE_Z)) @ Matrix.Rotation(L.TILT, 4, "X")


def well_polys():
    c = 0.7
    X = lambda u: L.OX + u * L.U
    ys = [L.key_xy(r, 0)[1] for r in range(5)]
    h = L.U / 2
    top, y12, y34 = ys[0] + h + c, ys[1] - h, ys[3] - h
    main = [(X(-0.5) - c, top), (X(-0.5) - c, y12), (X(-0.75) - c, y12), (X(-0.75) - c, y34 - c),
            (X(2) - c, y34 - c), (X(2) - c, ys[4] - h - c), (X(11) + c, ys[4] - h - c), (X(11) + c, y34 - c),
            (X(15.25) + c, y34 - c), (X(15.25) + c, y12 - c), (X(15.5) + c, y12 - c), (X(15.5) + c, top)]
    fx = X(L.FU)
    f = rect(fx - 0.75 * L.U - c, fx + 0.75 * L.U + c, y34 - c, top)
    return main, f


def dshape(cy, cz, w, h, d=1.4, r=2.0):
    """DB9 outline, wide side up, in (y, z)."""
    pts = [(cy - w / 2, cz + h / 2), (cy - w / 2 + d, cz - h / 2), (cy + w / 2 - d, cz - h / 2), (cy + w / 2, cz + h / 2)]
    out = []
    for i, p in enumerate(pts):
        p, a, b = Vector(p), Vector(pts[i - 1]), Vector(pts[(i + 1) % 4])
        s, e = p + (a - p).normalized() * r, p + (b - p).normalized() * r
        for k in range(4):
            t = k / 3
            out.append(tuple((1 - t) ** 2 * s + 2 * t * (1 - t) * p + t * t * e))
    return out


def body():
    ob = shell()
    # Lips around the rear openings
    lips = []
    for x0, x1, zt in ((L.CART[0], L.CART[1], L.SEAM_Z - 0.4), (L.USER[0], L.CASS[1], 21.2)):
        wedge = [(186, 0.5), (202.9, 0.5), (203.7, 1.3), (203.6, zt), (186, zt)]
        if x0 == L.CART[0]:
            wedge = [(max(y, 194), z) for y, z in wedge]
        lips.append(prism("l", wedge, x0 - 2.2, x1 + 2.2, "x", "case"))
    for x, y in L.FEET:
        lips.append(prism("l", circle(x, y, 8.6, 20), 0.0, 3, "z", "case", smooth=True))
    boolean(ob, join(lips, "lips"), "UNION")

    cut = []
    xf = plate_xf()
    for p in well_polys():
        cut.append(prism("c", p, -11, 8, "z", "well", xf))
    b, pl = L.BADGE, L.PILL
    for i, y in enumerate(L.GROOVES):
        w = 0.85
        spans = [(-202 - 5, 207)]
        if i in (1, 2, 3):
            spans = []
            x = -207
            for s in (b, pl):
                dy = abs(y - s[2])
                R = s[3] + 1.3
                ext = math.sqrt(max(R * R - dy * dy, 0)) - s[3]
                spans.append((x, s[0] - ext))
                x = s[1] + ext
            spans.append((x, 207))
        for x0, x1 in spans:
            lft, rgt = x0 <= -207, x1 >= 207
            zf, zs, xs = 70.4, 65.8, 199.0
            poly = []
            poly += [(x0, zs), (-xs, zs), (-xs, zf - 1), (-xs + 1.2, zf)] if lft else [(x0, zf)]
            poly += [(xs - 1.2, zf), (xs, zf - 1), (xs, zs), (x1, zs)] if rgt else [(x1, zf)]
            poly += [(x1, 76), (x0, 76)]
            cut.append(prism("c", poly, y - w, y + w, "y", "case"))
        if i < 5:
            for x0, x1 in L.VENTS:
                cut.append(prism("c", rect(x0, x1, y - 0.7, y + 0.7), 65, 71, "z", "well"))
    cut.append(prism("c", stadium(b), 71.5, 76, "z", "badge"))
    cut.append(prism("c", stadium(pl), 71.5, 76, "z", "pill"))
    # Right hand port recess
    y0, y1, z0, z1 = L.PANEL
    cut.append(prism("c", rrect(y0, y1, z0, z1, 4), 201.3, 210, "x", "panel"))
    for y in L.JOY:
        cut.append(prism("c", dshape(y, L.PORT_Z, 18.6, 10.6), 192.5, 202, "x", "black"))
    cut.append(prism("c", rect(L.SWITCH_Y - 7, L.SWITCH_Y + 7, L.PORT_Z - 9.4, L.PORT_Z + 7.2), 194, 202, "x", "black"))
    cut.append(prism("c", circle(L.DIN_Y, L.PORT_Z + 2, 8.4, 24), 194.5, 202, "x", "black"))
    # Rear openings
    R = 212
    x0, x1, z0, z1 = L.CART
    cut.append(prism("c", rect(x0, x1, z0, z1), 168, R, "y", "case"))
    for x0, x1, z0, z1 in (L.CASS, L.USER):
        cut.append(prism("c", rect(x0, x1, z0, z1), 180, R, "y", "case"))
    x0, x1, z0, z1 = L.RFSW
    cut.append(prism("c", rect(x0, x1, z0, z1), 198, R, "y", "black"))
    for x in L.REAR_DIN:
        cut.append(prism("c", rrect(x - 9, x + 9, 13.0, 30.0, (1.5, 1.5, 8.0, 8.0), 6), 197.5, R, "y", "black"))
    x, z = L.RF
    cut.append(prism("c", rrect(x - 7, x + 7, z - 7, 28.0, (0.6, 0.6, 6.5, 6.5), 6), 194, R, "y", "black"))
    boolean(ob, join(cut, "cut"), "DIFFERENCE")

    ex = []
    # DB9 pins
    for y in L.JOY:
        for n, dz in ((5, 1.4), (4, -1.4)):
            for i in range(n):
                p = circle(y + (i - (n - 1) / 2) * 2.77, L.PORT_Z + dz, 0.55, 5)
                ex.append(prism("e", p, 192.6, 200.4, "x", "gold", smooth=True, cap0=False))
    # Rocker switch, tipped to "on"
    s, z = L.SWITCH_Y, L.PORT_Z - 1.1
    poly = [(194.2, z - 7.9), (199.4, z - 7.9), (200.4, z), (202.8, z + 7.9), (194.2, z + 7.9)]
    vs = [(x, y, zz) for y in (s - 6.4, s + 6.4) for x, zz in poly]
    ex.append(new_obj("e", vs, [(0, 1, 2, 3, 4), (5, 6, 7, 8, 9)] + [(i, (i + 1) % 5, 5 + (i + 1) % 5, 5 + i) for i in range(5)], "black"))
    # DIN sockets
    ex.append(prism("e", circle(L.DIN_Y, L.PORT_Z + 2, 6.9, 24), 194.6, 201.0, "x", "black", smooth=True, cap0=False))
    for x in L.REAR_DIN:
        ex.append(prism("e", circle(x, L.REAR_DIN_Z, 7.4, 24), 197.6, 201.4, "y", "black", smooth=True, cap0=False))
    # RF jack
    x, z = L.RF
    ex.append(prism("e", circle(x, z, 4.4, 20), 194.1, 204.2, "y", "metal", smooth=True, cap0=False))
    ex.append(prism("e", circle(x, z, 3.1, 16), 204.2, 204.6, "y", "brown", smooth=True, cap0=False))
    # Channel switch
    x0, x1, z0, z1 = L.RFSW
    ex.append(prism("e", rect(x0 + 1, x1 - 5.2, z0 + 0.8, z1 - 1), 198, 202.6, "y", "black"))
    # Expansion connector and the shield fingers in front of it
    x0, x1, z0, z1 = L.CART
    ex.append(prism("e", rect(x0 + 5, x1 - 5, 17.5, 27.5), 168, 188, "y", "black"))
    for i in range(11):
        x = x0 + 8.5 + i * (x1 - x0 - 17) / 10
        vs = [(x + dx, y, zz) for dx in (-0.45, 0.45) for y, zz in ((182, 19), (188.5, 19), (199, 9), (196.5, 8.2), (182, 14))]
        ex.append(new_obj("e", vs, [(0, 1, 2, 3, 4), (5, 6, 7, 8, 9)] + [(i, (i + 1) % 5, 5 + (i + 1) % 5, 5 + i) for i in range(5)], "metal"))
    # Edge connectors, with their key slots
    for x0, x1, slots in ((-89.2, -58.6, (-69.7,)), (-174.2, -120.4, (-127.6, -164.4))):
        ed = [x0] + [e for s in sorted(slots) for e in (s - 0.7, s + 0.7)] + [x1]
        for a, b_ in zip(ed[::2], ed[1::2]):
            ex.append(prism("e", rect(a, b_, 14.4, 16.0), 180, 202, "y", "pcb"))
    # Power LED
    lx, ly = L.LED_X, L.PILL[2]
    ex.append(prism("e", circle(lx, ly, 4.3, 24), 71.5, 73.3, "z", "rubber", smooth=True, cap0=False))
    vs, fs, seg = [], [], 14
    rings = [(2.5, 73.2), (2.5, 74.2), (2.15, 75.3), (1.25, 76.2)]
    for r, z in rings:
        vs += [(x, y, z) for x, y in circle(lx, ly, r, seg)]
    vs.append((lx, ly, 76.55))
    for k in range(len(rings) - 1):
        fs += [(k * seg + i, k * seg + (i + 1) % seg, (k + 1) * seg + (i + 1) % seg, (k + 1) * seg + i) for i in range(seg)]
    k = (len(rings) - 1) * seg
    fs += [(k + i, k + (i + 1) % seg, k + seg) for i in range(seg)]
    led = new_obj("LED_Power", vs, fs, "led", True)
    # Rubber feet
    for x, y in L.FEET:
        ex.append(prism("e", circle(x, y, 6.0, 18), 1.0, -1.6, "z", "rubber", smooth=True, cap0=False))

    # Clean the boolean before the loose parts are joined on
    bm = bmesh.new()
    bm.from_mesh(ob.data)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=0.02)
    bmesh.ops.dissolve_degenerate(bm, dist=0.02, edges=bm.edges)
    bmesh.ops.dissolve_limit(bm, angle_limit=math.radians(0.4), verts=bm.verts, edges=bm.edges, delimit={"MATERIAL"})
    bmesh.ops.triangulate(bm, faces=bm.faces, ngon_method="EAR_CLIP")
    bm.to_mesh(ob.data)
    bm.free()
    ob = join([ob] + ex, "C64_Body")
    for me in (ob.data, led.data):
        bm = bmesh.new()
        bm.from_mesh(me)
        bmesh.ops.triangulate(bm, faces=bm.faces)
        bm.to_mesh(me)
        bm.free()
        me.polygons.foreach_set("use_smooth", [True] * len(me.polygons))
        me.set_sharp_from_angle(angle=math.radians(32))
    return ob, led


# ---------------------------------------------------------------- keys

def key_ring(x0, x1, y0, y1, r, nx):
    """Rounded rectangle, counter-clockwise, with nx segments on the long sides."""
    out = rrect(x0, x1, y0, y1, r, 3)
    a, b, c, d = out[0:4], out[4:8], out[8:12], out[12:16]
    lerp = lambda p, q: [(p[0] + (q[0] - p[0]) * i / nx, p[1] + (q[1] - p[1]) * i / nx) for i in range(1, nx)]
    return a + lerp(a[-1], b[0]) + b + c + lerp(c[-1], d[0]) + d


def make_key(name, row, w, grey):
    half = w * L.U / 2 - 0.42
    (yf, yb), (zf, zb) = L.CAP_Y, L.CAP_Z[row]
    space = name == "SPACE"
    if space:
        yf, yb = -6.9, 7.6
    # fraction of the skirt's height, then of its lean, with the corner radius
    lv = []
    for t, r in ((None, 0.9), (0.08, 1.0), (0.38, 1.2), (0.68, 1.5), (0.93, 2.1), (0.985, 2.4), (1.0, 2.4)):
        if t is None:
            lv.append((None, 0.0, -9.1, 9.1, r))
            continue
        k = t ** 1.9 if t < 0.95 else {0.985: 0.965, 1.0: 1.06}[t]
        lv.append((t, 0.15 + 3.0 * k, -9.0 + (yf + 9.0) * k, 9.05 + (yb - 9.05) * k, 1.3 if space else r))
    nx = 3 if w == 1 else 4
    hw = half - lv[-1][1]
    yc = (lv[-1][2] + lv[-1][3]) / 2
    hy = (lv[-1][3] - lv[-1][2]) / 2

    def plane(y):
        return zf + (zb - zf) * (y - yf) / (yb - yf)

    def dish(x, y):
        t = min(abs(x) / hw, 1)
        if space:
            return 1.1 * (1 - ((y - yc) / hy) ** 2)
        return -0.6 * (1 - t * t) if w == 1 else -0.25 * (1 - t ** 4)

    vs, fs = [], []
    n = 0
    for i, (z, ins, y0, y1, r) in enumerate(lv):
        ring = key_ring(-half + ins, half - ins, y0, y1, r, nx)
        n = len(ring)
        if z is None:
            vs += [(x, y, -4.6) for x, y in ring]
            continue
        f = min(1, max(0, z - 0.3) / 0.6)
        lift = {len(lv) - 1: 0.0, len(lv) - 2: -0.12}.get(i, 0.0)
        for x, y in ring:
            top = plane(min(max(y, yf), yb)) + f * dish(x, y)
            vs.append((x, y, top * z + lift if i >= len(lv) - 2 else top * z))
    for k in range(len(lv) - 1):
        fs += [(k * n + i, k * n + (i + 1) % n, (k + 1) * n + (i + 1) % n, (k + 1) * n + i) for i in range(n)]
    # Top: two inner rings, then a strip across
    base = (len(lv) - 1) * n
    for s in (0.55,):
        ring = [(x * (s if w == 1 else 1 - (1 - s) * hy / hw), yc + (y - yc) * s) for x, y, _ in vs[(len(lv) - 1) * n: len(lv) * n]]
        vs += [(x, y, plane(y) + dish(x, y)) for x, y in ring]
        fs += [(base + i, base + (i + 1) % n, base + n + (i + 1) % n, base + n + i) for i in range(n)]
        base += n
    # Wide keys close on a ridge line rather than a point
    cx = 0 if w == 1 else hw - hy
    ctr = [len(vs)] if w == 1 else [len(vs), len(vs) + 1]
    vs += [(x, yc, plane(yc) + dish(x, yc)) for x in ((0,) if w == 1 else (-cx, cx))]
    side = [ctr[-1] if vs[base + i][0] + vs[base + (i + 1) % n][0] > 0 else ctr[0] for i in range(n)]
    for i in range(n):
        if side[i] != side[i - 1]:
            fs.append((base + i, side[i], side[i - 1]))
        fs.append((base + i, base + (i + 1) % n, side[i]))
    ob = new_obj("Key_" + name, vs, fs, "keygrey" if grey else "keydark", True)
    # An open tube has no inside for recalc to go by
    bm = bmesh.new()
    bm.from_mesh(ob.data)
    bm.faces.ensure_lookup_table()
    if bm.faces[-1].normal.z < 0:
        bmesh.ops.reverse_faces(bm, faces=bm.faces)
    bmesh.ops.triangulate(bm, faces=bm.faces, quad_method="SHORT_EDGE")
    bm.to_mesh(ob.data)
    bm.free()
    return ob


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
        if m in ("keydark", "keygrey"):
            f = 1.75 if n.z > 0.75 else 1.6 if n.y < -0.5 else 1.0
            if o.name == "Key_SPACE":
                f = 1.0
        elif m in ("badge", "pill"):
            f = 2.2
        elif m == "well":
            f = 0.3
        elif m in ("panel", "led", "black", "pcb"):
            f = 1.2
        elif n.z < -0.7:
            f = 0.55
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


def geo():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.scene.unit_settings.system = "METRIC"
    b, led = body()
    root = bpy.data.objects.new("C64", None)
    kb = bpy.data.objects.new("Keyboard", None)
    for e in (root, kb):
        bpy.context.collection.objects.link(e)
        e.empty_display_size = 0.05
    kb.parent = root
    kb.location = (0, L.PLATE_Y / 1000, L.PLATE_Z / 1000)
    kb.rotation_euler = (L.TILT, 0, 0)
    b.parent = led.parent = root
    keys = []
    for name, row, u, w, _, _ in L.KEYS:
        k = make_key(name, row, w, name[0] == "F" and len(name) > 1)
        x, y = L.key_xy(row, u)
        k.parent = kb
        k.location = (x / 1000, y / 1000, 0)
        keys.append(k)
    obs = [b, led] + keys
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
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(WORK, "geo.blend"))


def material():
    mat = bpy.data.materials.new("C64")
    mat.use_nodes = True
    nt = mat.node_tree
    bsdf = nt.nodes["Principled BSDF"]

    def tex(name, cs):
        nd = nt.nodes.new("ShaderNodeTexImage")
        nd.image = bpy.data.images.load(os.path.join(HERE, "textures", name))
        nd.image.colorspace_settings.name = cs
        return nd

    nt.links.new(tex("c64_basecolor.png", "sRGB").outputs[0], bsdf.inputs["Base Color"])
    orm = tex("c64_orm.png", "Non-Color")
    sep = nt.nodes.new("ShaderNodeSeparateColor")
    nt.links.new(orm.outputs[0], sep.inputs[0])
    nt.links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
    nt.links.new(sep.outputs["Blue"], bsdf.inputs["Metallic"])
    nm = nt.nodes.new("ShaderNodeNormalMap")
    nt.links.new(tex("c64_normal.png", "Non-Color").outputs[0], nm.inputs["Color"])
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
    obs = [o for o in bpy.data.objects if o.type == "MESH"]
    lamp = mat.copy()
    lamp.name = "LED_Power"
    bsdf = lamp.node_tree.nodes["Principled BSDF"]
    bsdf.inputs["Emission Color"].default_value = (1.0, .05, .02, 1)
    bsdf.inputs["Emission Strength"].default_value = 1
    for o in obs:
        o.data.materials.clear()
        o.data.materials.append(lamp if o.name == "LED_Power" else mat)
        o.data.polygons.foreach_set("material_index", [0] * len(o.data.polygons))
    bpy.ops.outliner.orphans_purge(do_recursive=True)
    bpy.ops.export_scene.gltf(filepath=os.path.join(HERE, "c64.glb"), export_format="GLB", export_tangents=True,
                              export_animations=False, export_yup=True, export_image_format="AUTO", export_cameras=False, export_lights=False)
    # A ripple over the keyboard, only in the .blend
    keys = sorted((o for o in obs if o.name.startswith("Key_")), key=lambda o: (o.location.x, -o.location.y))
    for i, k in enumerate(keys):
        z = k.location.z
        for f, d in ((1, 0), (10 + i * 2, 0), (13 + i * 2, -L.TRAVEL / 1000), (19 + i * 2, 0)):
            k.location.z = z + d
            k.keyframe_insert("location", index=2, frame=f)
        k.animation_data.action.name = "KeyPress_Demo_" + k.name[4:]
        k.location.z = z
    bpy.context.scene.frame_end = 30 + 2 * len(keys)
    bpy.context.scene.frame_set(1)
    path = os.path.join(HERE, "c64.blend")
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=path)
    bpy.ops.file.make_paths_relative()
    bpy.ops.wm.save_as_mainfile(filepath=path)


{"geo": geo, "final": final}[STAGE]()
