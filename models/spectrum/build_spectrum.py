"""Build the ZX Spectrum. Run through build.sh:
  blender -b --python-exit-code 1 -P build_spectrum.py -- geo|final <workdir>"""

import math
import os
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
MATS = "case well black metal gold pcb rubber key white plate base".split()
M = {n: i for i, n in enumerate(MATS)}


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

def inward(P):
    out = []
    n = len(P)
    for i in range(n):
        a, b = (P[i] - P[i - 1]).normalized(), (P[(i + 1) % n] - P[i]).normalized()
        na, nb = Vector((a.y, -a.x)), Vector((b.y, -b.x))
        m = (na + nb).normalized()
        out.append(m / max(m.dot(na), 0.5))
    return out


def shell():
    P = [Vector(p) for p in L.PROFILE]
    n = len(P)
    R, seg = L.EDGE_R, 4
    F = L.PLATE[3]
    # x, inset, how far the foot of the slanted face comes forward
    secs = [(x, 0.0, 0.0) for x in (0, 35, 70)]
    for a in range(0, 91, 9):
        t = math.radians(a)
        secs.append((L.PLATE[0] - F + F * math.sin(t), 0.0, F * (1 - math.cos(t))))
    for i in reversed(range(seg + 1)):
        t = math.pi / 2 * i / seg
        secs.append((L.HW - R + R * math.cos(t), R * (1 - math.sin(t)), F))
    secs = [(-x, d, s) for x, d, s in reversed(secs[1:])] + secs
    vs, fs = [], []
    for x, d, s in secs:
        Q = []
        for p in P:
            q = p.copy()
            if L.RISER[0] < p.x < L.RISER[1]:
                # the foot follows the faceplate's corner, the top edge stays: a concave sweep
                q.x -= s * min(1, max(0, (L.TOP_Z - p.y) / (L.TOP_Z - L.CASE_Z))) ** 2.2
            Q.append(q)
        if d:
            Q = [q + m * d for q, m in zip(Q, inward(Q))]
            t = (P[-1] - P[0]).normalized()
            Q[0], Q[-1] = P[0] + t * d, P[-1] - t * d
        vs += [(x * (1 - L.LEAN * max(0, p.y - L.LEAN_Z)), q.x, q.y) for p, q in zip(P, Q)]
    for s in range(len(secs) - 1):
        for i in range(n):
            fs.append((s * n + i, s * n + (i + 1) % n, (s + 1) * n + (i + 1) % n, (s + 1) * n + i))
    # each end in two flat parts, the slab and the leaning rear
    mid = [i for i in range(n) if P[i].x == L.TOP_MID]
    hi = [i for i in range(n) if P[i].y >= L.LEAN_Z and i not in mid]
    lo = list(range(hi[-1], n)) + list(range(hi[0] + 1))
    for part in (hi, lo):
        fs.append(tuple(part))
        fs.append(tuple((len(secs) - 1) * n + i for i in part))
    return new_obj("Spectrum_Body", vs, fs, "case", True)


def logo():
    """The moulded lettering, standing on the top: cells of a grid over its blocks, walls where a cell has no neighbour."""
    lx, ly, lw = L.LOGO
    k = lw / 85.5
    xs = sorted({v for r in L.LOGO_RECTS for v in r[:2]})
    ys = sorted({v for r in L.LOGO_RECTS for v in r[2:]})
    on = lambda i, j: 0 <= i < len(xs) - 1 and 0 <= j < len(ys) - 1 and any(
        a <= (xs[i] + xs[i + 1]) / 2 <= b and c <= (ys[j] + ys[j + 1]) / 2 <= d for a, b, c, d in L.LOGO_RECTS)
    z0, z1 = L.TOP_Z - 0.05, L.TOP_Z + L.LOGO_H
    ids, vs, fs = {}, [], []

    def v(x, y, z):
        key = (x, y, z)
        if key not in ids:
            ids[key] = len(vs)
            vs.append((lx + x * k, ly + y * k, z))
        return ids[key]

    for i in range(len(xs) - 1):
        for j in range(len(ys) - 1):
            if not on(i, j):
                continue
            a, b, c, d = xs[i], xs[i + 1], ys[j], ys[j + 1]
            fs.append((v(a, c, z1), v(b, c, z1), v(b, d, z1), v(a, d, z1)))
            if not on(i, j - 1):
                fs.append((v(a, c, z0), v(b, c, z0), v(b, c, z1), v(a, c, z1)))
            if not on(i, j + 1):
                fs.append((v(b, d, z0), v(a, d, z0), v(a, d, z1), v(b, d, z1)))
            if not on(i - 1, j):
                fs.append((v(a, d, z0), v(a, c, z0), v(a, c, z1), v(a, d, z1)))
            if not on(i + 1, j):
                fs.append((v(b, c, z0), v(b, d, z0), v(b, d, z1), v(b, c, z1)))
    return new_obj("logo", vs, fs, "case", recalc=False)


def pockets(z0):
    g = L.HOLE
    out = []
    for name, row, x, w in L.KEYS:
        y = L.ROW_Y[row]
        p = rrect(x - w / 2 - g, x + w / 2 + g, y - L.KEY_D / 2 - g, y + L.KEY_D / 2 + g, 1.5, 3)
        out.append(prism("c", p, z0, L.PLATE_Z + 3, "z", "well"))
    return join(out, "cut")


def clean(ob, below=1e9):
    """Tidy a boolean's result. Faces above `below` keep the vertices they were built with."""
    bm = bmesh.new()
    bm.from_mesh(ob.data)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=0.02)
    bmesh.ops.dissolve_degenerate(bm, dist=0.02, edges=bm.edges)
    vv = [v for v in bm.verts if v.co.z < below]
    ee = [e for e in bm.edges if all(v.co.z < below for v in e.verts)]
    bmesh.ops.dissolve_limit(bm, angle_limit=math.radians(0.4), verts=vv, edges=ee, delimit={"MATERIAL"})
    bmesh.ops.triangulate(bm, faces=bm.faces, ngon_method="EAR_CLIP")
    bm.to_mesh(ob.data)
    bm.free()


def faceplate():
    """A sheet lying on the case; its wall goes down to the case, the lower part of it painted as the gap."""
    hw, y0, y1, rr, rf = L.PLATE
    ob = prism("plate", rrect(-hw, hw, y0, y1, (rr, rr, rf, rf), 5), L.CASE_Z, L.PLATE_Z, "z", "plate")
    boolean(ob, pockets(L.CASE_Z - 1), "DIFFERENCE")
    bm = bmesh.new()
    bm.from_mesh(ob.data)
    bmesh.ops.delete(bm, geom=[f for f in bm.faces if f.normal.z < -0.5], context="FACES")
    bm.to_mesh(ob.data)
    bm.free()
    clean(ob)
    return ob


def plate_xf():
    return Matrix.Translation((0, 0, L.FRONT_Z)) @ Matrix.Rotation(L.TILT, 4, "X") @ Matrix.Translation((0, 0, -L.CASE_Z))


def base():
    """The tray the shell sits on, set in from its edge, with a groove under it; its top is hidden inside."""
    i = L.BASE_IN
    lip = lambda y: L.SPLIT_Z[0] + (L.SPLIT_Z[1] - L.SPLIT_Z[0]) * y / L.DEPTH
    lv = ((2.4, lambda y: L.FOOT_H), (0.8, lambda y: L.FOOT_H + 0.3), (0.0, lambda y: L.FOOT_H + 1.3),
          (0.0, lambda y: lip(y) - 0.7), (0.9, lambda y: lip(y) - 0.7), (0.9, lambda y: lip(y) + 1.0))
    vs, fs = [], []
    for ins, h in lv:
        ring = rrect(-L.HW + i + ins, L.HW - i - ins, i + ins, L.BASE_REAR - ins, 3.0 - ins, 3)
        n = len(ring)
        vs += [(x, y, h(y)) for x, y in ring]
    for k in range(len(lv) - 1):
        fs += [(k * n + j, k * n + (j + 1) % n, (k + 1) * n + (j + 1) % n, (k + 1) * n + j) for j in range(n)]
    fs.append(tuple(range(n)))
    fs.append(tuple((len(lv) - 1) * n + j for j in range(n)))
    return new_obj("base", vs, fs, "base", True)


def body():
    ob = shell()
    boolean(ob, pockets(L.PLATE_Z - L.POCKET), "DIFFERENCE")
    clean(ob, L.CASE_Z + 0.5)
    ob = join([ob, faceplate(), logo()], "upper")
    ob.data.transform(plate_xf())

    # the rear openings are in the base, up to the shell's edge
    lo = base()
    cut = []
    R, z, top = 150, L.SOCKET_Z, L.SPLIT_Z[1] + 2
    cut.append(prism("c", rrect(L.DC_X - 6.5, L.DC_X + 6.5, z - 4.2, top, 2.5, 3), 133, R, "y", "black"))
    for x in (L.MIC_X, L.EAR_X):
        cut.append(prism("c", rrect(x - 5.6, x + 5.6, z - 3.8, top, 2.5, 3), 133, R, "y", "black"))
    cut.append(prism("c", rrect(L.TV_X - 7.5, L.TV_X + 7.5, z - 4.4, top, 1.5, 2), 133, R, "y", "black"))
    x0, x1 = L.EDGE
    cut.append(prism("c", rect(x0, x1, 129, R), -1, 3.0, "z", "pcb"))
    cut.append(prism("c", rect(x0 + 2, x1 - 2, z - 2.8, top), 130, R, "y", "black"))
    boolean(lo, join(cut, "cut"), "DIFFERENCE")
    clean(lo)

    ex = [ob, lo]
    # Power socket with its pin
    ex.append(prism("e", circle(L.DC_X, L.SOCKET_Z, 3.6, 14), 133.1, 138.0, "y", "black", smooth=True, cap0=False))
    ex.append(prism("e", circle(L.DC_X, L.SOCKET_Z, 1.0, 6), 133.1, 139.5, "y", "gold", smooth=True, cap0=False))
    # Jacks and the TV socket, set back in their openings
    for x in (L.MIC_X, L.EAR_X):
        ex.append(prism("e", circle(x, L.SOCKET_Z, 3.0, 12), 133.1, 138.0, "y", "metal", smooth=True, cap0=False))
    ex.append(prism("e", circle(L.TV_X, L.SOCKET_Z + 0.2, 4.3, 14), 133.1, 139.0, "y", "metal", smooth=True, cap0=False))
    ex.append(prism("e", circle(L.TV_X, L.SOCKET_Z + 0.2, 3.2, 10), 139.0, 139.3, "y", "white", smooth=True, cap0=False))
    # Circuit board, its edge inside the slot
    ex.append(prism("e", rect(x0 + 2.5, x1 - 2.5, 130.1, L.BOARD_Y), L.SOCKET_Z - 1.6, L.SOCKET_Z - 0.2, "z", "pcb"))
    for a, b, c, d in L.FEET:
        ex.append(prism("e", rrect(a, b, c, d, 1.0, 1), 1.9, 0.0, "z", "rubber", cap0=False))

    ob = join(ex, "Spectrum_Body")
    me = ob.data
    bm = bmesh.new()
    bm.from_mesh(me)
    bmesh.ops.triangulate(bm, faces=bm.faces)
    bm.to_mesh(me)
    bm.free()
    me.polygons.foreach_set("use_smooth", [True] * len(me.polygons))
    me.set_sharp_from_angle(angle=math.radians(32))
    return ob


# ---------------------------------------------------------------- keys

def make_key(name, w):
    hw, hd = w / 2, L.KEY_D / 2
    H, T = L.KEY_H, L.KEY_TAPER
    # inset, height, corner radius: straight tapered sides, a small edge radius, a flat top
    lv = ((0.0, -L.KEY_SKIRT, 1.2), (0.0, 0.3, 1.2), (T - 0.12, H - 0.4, 1.1), (T + 0.05, H - 0.12, 1.0), (T + 0.35, H, 0.8))
    vs, fs = [], []
    for ins, z, r in lv:
        ring = rrect(-hw + ins, hw - ins, -hd + ins, hd - ins, r, 4)
        n = len(ring)
        vs += [(x, y, z) for x, y in ring]
    for k in range(len(lv) - 1):
        fs += [(k * n + i, k * n + (i + 1) % n, (k + 1) * n + (i + 1) % n, (k + 1) * n + i) for i in range(n)]
    base = (len(lv) - 1) * n
    c = len(vs)
    vs.append((0, 0, H))
    fs += [(base + i, base + (i + 1) % n, c) for i in range(n)]
    ob = new_obj("Key_" + name, vs, fs, "key", True)
    bm = bmesh.new()
    bm.from_mesh(ob.data)
    bm.faces.ensure_lookup_table()
    if bm.faces[-1].normal.z < 0:
        bmesh.ops.reverse_faces(bm, faces=bm.faces)
    bmesh.ops.triangulate(bm, faces=bm.faces, quad_method="SHORT_EDGE")
    bm.to_mesh(ob.data)
    bm.free()
    ob.data.set_sharp_from_angle(angle=math.radians(50))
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
        if m == "key":
            f = 2.5 if n.z > 0.75 else 0.8
        elif m == "well":
            f = 0.3
        elif m == "plate":
            f = 2.0 if n.z > 0.9 else 0.6
        elif m not in ("case", "base"):
            f = 1.0
        elif m == "base":
            f = 0.75 if n.z < -0.7 else 0.05 if n.z > 0.9 else 1.3 if n.y > 0.7 else 1.0
        elif n.z > 0.9:
            f = 0.3 if z < 0.0235 else 1.4
        elif n.z < -0.7:
            f = 0.05
        elif n.y > 0.7:
            f = 1.3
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


def geo():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.scene.unit_settings.system = "METRIC"
    b = body()
    root = bpy.data.objects.new("Spectrum", None)
    kb = bpy.data.objects.new("Keyboard", None)
    for e in (root, kb):
        bpy.context.collection.objects.link(e)
        e.empty_display_size = 0.05
    kb.parent = root
    kb.location = plate_xf() @ Vector((0, 0, L.PLATE_Z)) / 1000
    kb.rotation_euler = (L.TILT, 0, 0)
    b.parent = root
    keys = []
    for name, row, x, w in L.KEYS:
        k = make_key(name, w)
        k.parent = kb
        k.location = (x / 1000, L.ROW_Y[row] / 1000, 0)
        keys.append(k)
    obs = [b] + keys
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
    mat = bpy.data.materials.new("Spectrum")
    mat.use_nodes = True
    nt = mat.node_tree
    bsdf = nt.nodes["Principled BSDF"]

    def tex(name, cs):
        nd = nt.nodes.new("ShaderNodeTexImage")
        nd.image = bpy.data.images.load(os.path.join(HERE, "textures", name))
        nd.image.colorspace_settings.name = cs
        return nd

    nt.links.new(tex("spectrum_basecolor.png", "sRGB").outputs[0], bsdf.inputs["Base Color"])
    orm = tex("spectrum_orm.png", "Non-Color")
    sep = nt.nodes.new("ShaderNodeSeparateColor")
    nt.links.new(orm.outputs[0], sep.inputs[0])
    nt.links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
    nt.links.new(sep.outputs["Blue"], bsdf.inputs["Metallic"])
    nm = nt.nodes.new("ShaderNodeNormalMap")
    nt.links.new(tex("spectrum_normal.png", "Non-Color").outputs[0], nm.inputs["Color"])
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
    for o in obs:
        o.data.materials.clear()
        o.data.materials.append(mat)
        o.data.polygons.foreach_set("material_index", [0] * len(o.data.polygons))
    bpy.ops.outliner.orphans_purge(do_recursive=True)
    bpy.ops.export_scene.gltf(filepath=os.path.join(HERE, "spectrum.glb"), export_format="GLB", export_tangents=True,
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
    path = os.path.join(HERE, "spectrum.blend")
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=path)
    bpy.ops.file.make_paths_relative()
    bpy.ops.wm.save_as_mainfile(filepath=path)


{"geo": geo, "final": final}[STAGE]()
