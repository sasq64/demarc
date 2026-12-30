"""Build the IBM Model M: blender -b -t 5 -P build_modelm.py -- geo|final <workdir> [noao]"""

import json
import math
import os
import struct
import sys

import bmesh
import bpy
import numpy as np
from mathutils import Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import layout as L

ARGS = sys.argv[sys.argv.index("--") + 1:]
STAGE, WORK = ARGS[0], ARGS[1]
LED_COLOR = {"LED_Num": (.2, 1.0, .1), "LED_Caps": (.2, 1.0, .1), "LED_Scroll": (.2, 1.0, .1)}


class Mesh:
    def __init__(s):
        s.v, s.f, s.uv, s.ix = [], [], [], {}

    def vert(s, p, key=None):
        key = key or tuple(round(c, 4) for c in p)
        if key not in s.ix:
            s.ix[key] = len(s.v)
            s.v.append(tuple(p))
        return s.ix[key]

    def face(s, pts, uvs, towards=None, away=None):
        """A face of points with their UVs, turned so that its normal points to `towards` or from `away`."""
        n = Vector((0, 0, 0))
        for i in range(len(pts)):
            a, b = Vector(pts[i]), Vector(pts[(i + 1) % len(pts)])
            n += Vector(((a.y - b.y) * (a.z + b.z), (a.z - b.z) * (a.x + b.x), (a.x - b.x) * (a.y + b.y)))
        if n.length < 1e-9:
            return
        c = sum((Vector(p) for p in pts), Vector()) / len(pts)
        want = Vector(towards) if towards is not None else c - Vector(away)
        if n.dot(want) < 0:
            pts, uvs = pts[::-1], uvs[::-1]
        ix, uu = [], []
        for p, u in zip(pts, uvs):
            i = s.vert(p)
            if i not in ix:
                ix.append(i)
                uu.append(u)
        if len(ix) >= 3:
            s.f.append(ix)
            s.uv.append(uu)

    def obj(s, name, sharp=35.0):
        me = bpy.data.meshes.new(name)
        me.from_pydata([Vector(v) / 1000 for v in s.v], [], s.f)
        uv = me.uv_layers.new(name="UVMap")
        i = 0
        for f, u in zip(s.f, s.uv):
            for t in u:
                uv.data[i].uv = t
                i += 1
        bm = bmesh.new()
        bm.from_mesh(me)
        for e in bm.edges:
            e.smooth = len(e.link_faces) == 2 and e.calc_face_angle(0) < math.radians(sharp)
        for f in bm.faces:
            f.smooth = True
        bmesh.ops.triangulate(bm, faces=bm.faces[:])
        bm.to_mesh(me)
        bm.free()
        o = bpy.data.objects.new(name, me)
        bpy.context.collection.objects.link(o)
        return o


# ---------------------------------------------------------------- the case
def stations():
    r = L.END_R
    half = [(L.HW - r + r * math.sin(math.radians(a)), r * (1 - math.cos(math.radians(a)))) for a in (0, 22.5, 45, 67.5, 90)]
    return [(-x, d) for x, d in reversed(half)] + half


def end_d(x):
    r = L.END_R
    t = abs(x) - (L.HW - r)
    return 0.0 if t <= 0 else r - math.sqrt(max(0.0, r * r - t * t))


def body_top(m):
    R = L.RAMP
    xs = {x for x, _ in stations()} | {-L.PANEL_HW, L.PANEL_HW, L.LOCK_RIM[0]}
    for f in (.25, .5, .75, 1):
        xs |= {f * R - L.PANEL_HW, L.PANEL_HW - f * R, L.LOCK_RIM[0] - f * R}
    for x0, x1, _, _ in L.WELLS:
        xs |= {round(x0, 3), round(x1, 3)}
    xs = sorted(xs)
    al = {0.0, L.PANEL_A, L.LOCK_RIM[1]}
    for f in (.25, .5, .75, 1):
        al |= {f * R, L.PANEL_A - f * R, L.LOCK_RIM[1] - f * R}
    for _, _, a0, a1 in L.WELLS:
        al |= {round(a0, 3), round(a1, 3)}
    for r in range(1, 5):  # the main block's rows, so that the bed is round
        al.add(round(L.ROW_A[r] + L.U / 2, 3))
    al = sorted(al)
    al = [a for i, a in enumerate(al) if i == 0 or a - al[i - 1] > 0.05]
    extra = []
    for a0, a1 in zip(al, al[1:]):
        n = math.ceil((a1 - a0) / 10.0)
        extra += [a0 + (a1 - a0) * k / n for k in range(1, n)]
    al = sorted(al + extra)
    lines = [("y", L.TOP_Y[0])] + [("a", a) for a in al] + [("y", L.TOP_Y[1])]

    def cls(i, j):
        xm = (xs[i] + xs[i + 1]) / 2
        if lines[j][0] == "y" or lines[j + 1][0] == "y" or abs(xm) > L.PANEL_HW:
            return "rim"
        am = (lines[j][1] + lines[j + 1][1]) / 2
        if xm > L.LOCK_RIM[0] and am > L.LOCK_RIM[1]:
            return "lock"
        return "floor" if any(x0 < xm < x1 and a0 < am < a1 for x0, x1, a0, a1 in L.WELLS) else "panel"

    def plan_y(j):
        return lines[j][1] if lines[j][0] == "y" else L.bed(lines[j][1])[0]

    def pos(i, j, level):
        x = xs[i]
        if level in ("rim", "lock"):
            y = plan_y(j)
            y, z = L.shrink(y, L.top(y), end_d(x))
            if level == "lock":
                z += L.lock_lift(x, lines[j][1])
        else:
            y, z = L.bed(lines[j][1], L.WELL_FLOOR if level == "floor" else 0.0)
            if level == "panel":
                z += (L.top(y) - z) * ramp(i, j)
        return (L.lean(x, z), y, z)

    def ramp(i, j):
        x, a = xs[i], lines[j][1]
        if lines[j][0] == "y":
            return 1.0
        d = min(L.PANEL_HW - abs(x), a, L.PANEL_A - a, math.hypot(max(0.0, L.LOCK_RIM[0] - x), max(0.0, L.LOCK_RIM[1] - a)))
        t = max(0.0, min(1.0, 1 - d / R))
        return t * t * (3 - 2 * t)

    rank = {"lock": 3, "rim": 2, "panel": 1, "floor": 0}
    nx, nj = len(xs) - 1, len(lines) - 1
    C = [[cls(i, j) for i in range(nx)] for j in range(nj)]
    inner = lambda i: xs[i] >= -(L.HW - L.END_R) - 1e-6 and xs[i + 1] <= L.HW - L.END_R + 1e-6
    flat = lambda i, j: C[j][i] != "panel" or not any(ramp(a, b) for a in (i, i + 1) for b in (j, j + 1))
    for j in range(nj):
        i = 0
        while i < nx:
            k = i
            while k + 1 < nx and C[j][k + 1] == C[j][i] and inner(i) and inner(k + 1) and flat(i, j) and flat(k + 1, j):
                k += 1
            c = C[j][i]
            q = [(i, j), (k + 1, j), (k + 1, j + 1), (i, j + 1)]
            m.face([pos(a, b, c) for a, b in q], [L.uv_top(xs[a], plan_y(b)) for a, b in q], towards=(0, 0, 1))
            i = k + 1
    S = 0.6  # a wall's foot is this far into the lower cell on the texture
    for j in range(nj):  # walls along y, between columns
        for i in range(1, nx):
            a, b = C[j][i - 1], C[j][i]
            if a == b:
                continue
            lo_right = rank[b] < rank[a]
            hi, lo = (a, b) if lo_right else (b, a)
            dx = S if lo_right else -S
            pts = [pos(i, j, hi), pos(i, j + 1, hi), pos(i, j + 1, lo), pos(i, j, lo)]
            uvs = [L.uv_top(xs[i], plan_y(j)), L.uv_top(xs[i], plan_y(j + 1)), L.uv_top(xs[i] + dx, plan_y(j + 1)), L.uv_top(xs[i] + dx, plan_y(j))]
            m.face(pts, uvs, towards=(dx, 0, 0))
    for i in range(nx):  # walls along x, between rows
        for j in range(1, nj):
            a, b = C[j - 1][i], C[j][i]
            if a == b:
                continue
            lo_rear = rank[b] < rank[a]
            hi, lo = (a, b) if lo_rear else (b, a)
            dy = S if lo_rear else -S
            pts = [pos(i, j, hi), pos(i + 1, j, hi), pos(i + 1, j, lo), pos(i, j, lo)]
            uvs = [L.uv_top(xs[i], plan_y(j)), L.uv_top(xs[i + 1], plan_y(j)), L.uv_top(xs[i + 1], plan_y(j) + dy), L.uv_top(xs[i], plan_y(j) + dy)]
            m.face(pts, uvs, towards=(0, dy, 0))


def body_wrap(m):
    st = stations()
    for (x0, d0), (x1, d1) in zip(st, st[1:]):
        for (ya, za, wa), (yb, zb, wb) in zip(L.UNROLL, L.UNROLL[1:]):
            if za == zb == L.SEAM_Z:  # round the tray only
                cs = [L.uv_swatch("case", 0, 0)] * 4
                cuts = [(ya, yb)] if abs(x0 + x1) > 1 else [(ya, L.DEPTH - L.TRAY[2]), (L.TRAY[1], yb)]
                for u, v in cuts:
                    m.face([(x, *L.shrink(y, za, d)) for x, y, d in ((x0, u, d0), (x1, u, d1), (x1, v, d1), (x0, v, d0))], cs, towards=(0, 0, -1))
                continue
            pts = [(x, *L.shrink(y, z, d)) for x, y, z, d in ((x0, ya, za, d0), (x1, ya, za, d1), (x1, yb, zb, d1), (x0, yb, zb, d0))]
            pts = [(L.lean(x, z), y, z) for x, y, z in pts]
            uvs = [L.uv_wrap(x0, wa), L.uv_wrap(x1, wa), L.uv_wrap(x1, wb), L.uv_wrap(x0, wb)]
            c = ((x0 + x1) / 2, L.Y_MID, L.Z_MID)
            m.face(pts, uvs, away=c)
    for side, sx in ((0, 1), (1, -1)):
        pts = [(sx * L.HW, *L.shrink(y, z, L.END_R)) for y, z in L.PROFILE]
        pts = [(L.lean(x, z), y, z) for x, y, z in pts]
        m.face(pts, [L.uv_end(side, y, z) for y, z in L.PROFILE], towards=(sx, 0, 0))


def box(m, x0, x1, y0, y1, z0, z1, sw, skip=()):
    """A box, flat coloured from a swatch."""
    P = lambda x, y, z: (x, y, z)
    faces = {"-x": [(x0, y0, z0), (x0, y1, z0), (x0, y1, z1), (x0, y0, z1)], "+x": [(x1, y0, z0), (x1, y1, z0), (x1, y1, z1), (x1, y0, z1)],
             "-y": [(x0, y0, z0), (x1, y0, z0), (x1, y0, z1), (x0, y0, z1)], "+y": [(x0, y1, z0), (x1, y1, z0), (x1, y1, z1), (x0, y1, z1)],
             "-z": [(x0, y0, z0), (x1, y0, z0), (x1, y1, z0), (x0, y1, z0)], "+z": [(x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1)]}
    c = ((x0 + x1) / 2, (y0 + y1) / 2, (z0 + z1) / 2)
    for k, pts in faces.items():
        if k not in skip:
            m.face(pts, [L.uv_swatch(sw, -20, -20), L.uv_swatch(sw, 20, -20), L.uv_swatch(sw, 20, 20), L.uv_swatch(sw, -20, 20)], away=c)


def body():
    m = Mesh()
    body_top(m)
    body_wrap(m)
    # the badge: an oval, a little proud of the rim
    bx, by, ra, rb, bh = L.BADGE
    n = 20
    ring = [(bx + ra * math.cos(2 * math.pi * k / n), by + rb * math.sin(2 * math.pi * k / n)) for k in range(n)]
    up = Vector((0, -math.sin(L.TILT), math.cos(L.TILT)))
    m.face([(x, y, L.top(y) + bh) for x, y in ring], [L.uv_top(x, y) for x, y in ring], towards=up)
    for (xa, ya), (xb, yb) in zip(ring, ring[1:] + ring[:1]):
        m.face([(xa, ya, L.top(ya) - .1), (xb, yb, L.top(yb) - .1), (xb, yb, L.top(yb) + bh), (xa, ya, L.top(ya) + bh)],
               [L.uv_swatch("badge", 0, 0), L.uv_swatch("badge", 9, 0), L.uv_swatch("badge", 9, 9), L.uv_swatch("badge", 0, 9)], away=(bx, by, L.top(by)))
    # the plug and the cable's stub at the rear
    cx, cz, cr, cl = L.CABLE
    pw, ph, pd = L.PLUG
    box(m, cx - pw / 2, cx + pw / 2, L.DEPTH - .2, L.DEPTH + pd, cz - ph / 2, cz + ph / 2, "cable", skip=("-y",))
    n = 12
    circ = [(cx + cr * math.cos(2 * math.pi * k / n), cz + cr * math.sin(2 * math.pi * k / n)) for k in range(n)]
    y0, y1 = L.DEPTH + pd, L.DEPTH + pd + cl
    for (xa, za), (xb, zb) in zip(circ, circ[1:] + circ[:1]):
        m.face([(xa, y0, za), (xb, y0, zb), (xb, y1, zb), (xa, y1, za)],
               [L.uv_swatch("cable", -20, -20), L.uv_swatch("cable", 20, -20), L.uv_swatch("cable", 20, 20), L.uv_swatch("cable", -20, 20)], away=(cx, (y0 + y1) / 2, cz))
    m.face([(x, y1, z) for x, z in circ], [L.uv_swatch("cable", 30 * (x - cx) / cr, 30 * (z - cz) / cr) for x, z in circ], towards=(0, 1, 0))
    # the tray under the upper shell
    ex, ef, er = L.TRAY
    x0, x1, y0, y1 = ex - L.HW, L.HW - ex, ef, L.DEPTH - er
    box(m, x0, x1, y0, y1, L.BOTTOM_Z, L.SEAM_Z + .1, "case", skip=("+z", "-z"))
    q = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
    m.face([(x, y, L.BOTTOM_Z) for x, y in q], [L.uv_wrap(x, L.bottom_w(y)) for x, y in q], towards=(0, 0, -1))
    for x, y, r in L.FEET:
        circ = [(x + r * math.cos(2 * math.pi * k / 10), y + r * math.sin(2 * math.pi * k / 10)) for k in range(10)]
        sw = [L.uv_swatch("cork", 0, 0)] * 4
        for (xa, ya), (xb, yb) in zip(circ, circ[1:] + circ[:1]):
            m.face([(xa, ya, 0), (xb, yb, 0), (xb, yb, L.BOTTOM_Z + .1), (xa, ya, L.BOTTOM_Z + .1)], sw, away=(x, y, 1))
        m.face([(xa, ya, 0) for xa, ya in circ], [L.uv_swatch("cork", 0, 0)] * 10, towards=(0, 0, -1))
    for x, y, w in L.PADS:
        box(m, x - w / 2, x + w / 2, y - w / 2, y + w / 2, 0, L.BOTTOM_Z + .1, "case", skip=("+z",))
    return m.obj("ModelM_Body")


# ---------------------------------------------------------------- keys
def ring(hw, hd, cy, r, z):
    """A rounded rectangle about (0, cy), three points a corner."""
    r = min(r, hw - .01, hd - .01)
    out = []
    for sx, sy, a0 in ((1, -1, -90), (1, 1, 0), (-1, 1, 90), (-1, -1, 180)):
        for k in range(3):
            a = math.radians(a0 + 45 * k)
            out.append((sx * (hw - r) + r * math.cos(a), cy + sy * (hd - r) + r * math.sin(a), z))
    return out


def make_key(name, x, a, w, d):
    m = Mesh()
    hw, hd = w / 2 - L.KEY_GAP / 2, d / 2 - L.KEY_GAP / 2
    side, front, rear = L.TOP_INSET
    rings = []
    for f, e, z, r in ((0, 0, L.KEY_SKIRT, 1.2), (.8, 0, L.KEY_TOP - 3.2, 1.8), (.94, 0, L.KEY_TOP - .9, 2.0), (1, .8, L.KEY_TOP, 1.6)):
        cy = f * (front - rear) / 2
        rings.append([(px, py, pz - f * L.TOP_SLOPE * (py - cy)) for px, py, pz in ring(hw - f * side - e, hd - f * (front + rear) / 2 - e, cy, r, z)])
    uv = lambda p: L.uv_key(x + p[0], a + p[1])
    for n, (r0, r1) in enumerate(zip(rings, rings[1:])):
        for k in range(12):
            q = [r0[k], r0[(k + 1) % 12], r1[(k + 1) % 12], r1[k]]
            if name in L.FRONT and n == 0 and k == 11:
                m.face(q, [L.uv_front(name, p[0], p[2]) for p in q], away=(0, 0, 4))
                continue
            m.face(q, [uv(p) for p in q], away=(0, 0, 4))
    m.face(rings[-1], [uv(p) for p in rings[-1]], towards=(0, 0, 1))
    o = m.obj("Key_" + name, sharp=55.0)
    y, z = L.bed(a)
    o.location = (x / 1000, y / 1000, z / 1000)
    o.rotation_euler = (L.bed_angle(a), 0, 0)
    return o


def leds():
    out = []
    ln, lw, dx, da = L.LED
    cell = (L.LOCK[1] - L.LOCK[0]) / 3
    for i, name in enumerate(("LED_Num", "LED_Caps", "LED_Scroll")):
        x, a = L.LOCK[0] + i * cell + dx + ln / 2, L.LOCK[2] + da
        m = Mesh()
        q = [(-ln / 2, -lw / 2, 0), (ln / 2, -lw / 2, 0), (ln / 2, lw / 2, 0), (-ln / 2, lw / 2, 0)]
        m.face(q, [L.uv_top(x + p[0], L.bed(a + p[1])[0]) for p in q], towards=(0, 0, 1))
        o = m.obj(name)
        y = L.bed(a)[0]
        o.location = (L.lean(x, L.top(y)) / 1000, y / 1000, (L.top(y) + L.lock_lift(x, a) + .2) / 1000)
        o.rotation_euler = (L.TILT + math.atan(L.LOCK_LIFT / (L.bed(L.PANEL_A)[0] - L.bed(L.LOCK_RIM[1])[0])), 0, 0)
        out.append(o)
    return out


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
    for d in dup:
        d.select_set(True)
    bpy.context.view_layer.objects.active = dup[0]
    bpy.ops.object.join()
    j = bpy.context.view_layer.objects.active
    img = bpy.data.images.new("ao", 2048, 2048, float_buffer=True)
    mat = bpy.data.materials.new("ao")
    mat.use_nodes = True
    nd = mat.node_tree.nodes.new("ShaderNodeTexImage")
    nd.image = img
    mat.node_tree.nodes.active = nd
    j.data.materials.clear()
    j.data.materials.append(mat)
    sc.render.engine = "CYCLES"
    sc.cycles.samples = 128
    sc.world = sc.world or bpy.data.worlds.new("w")
    sc.world.light_settings.distance = 0.03
    bpy.ops.object.select_all(action="DESELECT")
    j.select_set(True)
    bpy.context.view_layer.objects.active = j
    bpy.ops.object.bake(type="AO", margin=6)
    a = np.zeros(2048 * 2048 * 4, np.float32)
    img.pixels.foreach_get(a)
    np.save(os.path.join(WORK, "ao.npy"), a.reshape(2048, 2048, 4)[..., 0])
    bpy.data.objects.remove(j)
    for o in obs:
        o.hide_render = False


def empty(name, parent):
    e = bpy.data.objects.new(name, None)
    bpy.context.collection.objects.link(e)
    e.empty_display_size = 0.05
    e.parent = parent
    return e


def geo():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.scene.unit_settings.system = "METRIC"
    root = empty("ModelM", None)
    kb = empty("Keyboard", root)
    b = body()
    b.parent = root
    lamps = leds()
    keys = [make_key(*k[:5]) for k in L.KEYS]
    for o in keys + lamps:
        o.parent = kb
    obs = [b] + lamps + keys
    for o in obs:
        bpy.ops.object.select_all(action="DESELECT")
        o.select_set(True)
        bpy.context.view_layer.objects.active = o
        m = o.modifiers.new("wn", "WEIGHTED_NORMAL")
        m.keep_sharp, m.weight = True, 80
        bpy.ops.object.modifier_apply(modifier="wn")
    bpy.context.view_layer.update()
    n = lambda os_: sum(len(p.vertices) - 2 for o in os_ for p in o.data.polygons)
    print("TRIS", n(obs), "keys", n(keys), "body", n([b]), "leds", n(lamps))
    if "noao" in ARGS:
        np.save(os.path.join(WORK, "ao.npy"), np.ones((2048, 2048), np.float32))
    else:
        bake_ao(obs)
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(WORK, "geo.blend"))


def material():
    mat = bpy.data.materials.new("ModelM")
    mat.use_backface_culling = True
    mat.use_nodes = True
    nt = mat.node_tree
    bsdf = nt.nodes["Principled BSDF"]

    def tex(name, cs):
        nd = nt.nodes.new("ShaderNodeTexImage")
        nd.image = bpy.data.images.load(os.path.join(HERE, "textures", name))
        nd.image.colorspace_settings.name = cs
        return nd

    nt.links.new(tex("modelm_basecolor.png", "sRGB").outputs[0], bsdf.inputs["Base Color"])
    orm = tex("modelm_orm.png", "Non-Color")
    sep = nt.nodes.new("ShaderNodeSeparateColor")
    nt.links.new(orm.outputs[0], sep.inputs[0])
    nt.links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
    nt.links.new(sep.outputs["Blue"], bsdf.inputs["Metallic"])
    nm = nt.nodes.new("ShaderNodeNormalMap")
    nt.links.new(tex("modelm_normal.png", "Non-Color").outputs[0], nm.inputs["Color"])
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
    root = bpy.data.objects["ModelM"]
    obs = [o for o in bpy.data.objects if o.type == "MESH"]
    lamps = {}
    for o in obs:
        m = mat
        if o.name in LED_COLOR:
            m = lamps[o.name] = mat.copy()
            m.name = o.name
            b = m.node_tree.nodes["Principled BSDF"]
            b.inputs["Emission Color"].default_value = (*LED_COLOR[o.name], 1)
            b.inputs["Emission Strength"].default_value = float(o.name == "LED_Num")
        o.data.materials.clear()
        o.data.materials.append(m)
        o.data.polygons.foreach_set("material_index", [0] * len(o.data.polygons))
    bpy.ops.outliner.orphans_purge(do_recursive=True)
    path = os.path.join(HERE, "modelm.glb")
    bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", export_tangents=True, export_animations=False, export_yup=True,
                              export_image_format="AUTO", export_cameras=False, export_lights=False)
    note_colors(path)
    for name, m in lamps.items():  # a switch for each light, only in the .blend
        root[name] = name == "LED_Num"
        d = m.node_tree.driver_add('nodes["Principled BSDF"].inputs["Emission Strength"].default_value').driver
        d.type = "SCRIPTED"
        v = d.variables.new()
        v.name = "on"
        v.targets[0].id = root
        v.targets[0].data_path = f'["{name}"]'
        d.expression = "on * 3"
    path = os.path.join(HERE, "modelm.blend")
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
