"""Build the desk lamp. Run through build.sh:
  blender -b -t 5 --python-exit-code 1 -P build_lamp.py -- geo|final <workdir>"""

import math
import os
import sys

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True
sys.path.insert(0, HERE)
import layout as L

STAGE, WORK = sys.argv[sys.argv.index("--") + 1:][:2]
MATS = "enamel white zinc black cable spring".split()
M = {n: i for i, n in enumerate(MATS)}
AO = 1024


def part(verts, faces, mat, sharp=40, aux=None):
    me = bpy.data.meshes.new("part")
    me.from_pydata([tuple(v) for v in verts], [], faces)
    for n in MATS:
        me.materials.append(bpy.data.materials.get(n) or bpy.data.materials.new(n))
    ids = [M[m] for m in mat] if isinstance(mat, (list, tuple)) else [M[mat]] * len(faces)
    me.polygons.foreach_set("material_index", ids)
    me.polygons.foreach_set("use_smooth", [True] * len(faces))
    uv = me.uv_layers.new(name="aux")
    for l in me.loops:
        uv.data[l.index].uv = (aux[l.vertex_index] if aux else 0.0, 0.0)
    bm = bmesh.new()
    bm.from_mesh(me)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    lim = math.radians(sharp)
    for e in bm.edges:
        e.smooth = len(e.link_faces) == 2 and e.calc_face_angle() < lim
    bm.to_mesh(me)
    bm.free()
    ob = bpy.data.objects.new("part", me)
    bpy.context.collection.objects.link(ob)
    return ob


def join(obs, name):
    bpy.ops.object.select_all(action="DESELECT")
    for o in obs:
        o.select_set(True)
    bpy.context.view_layer.objects.active = obs[0]
    if len(obs) > 1:
        bpy.ops.object.join()
    obs[0].name = obs[0].data.name = name
    return obs[0]


def lathe(prof, mat, n=36, xf=None, angs=None, skip=()):
    """Turn (r, h) points about Z. `mat` may list one name per profile span;
    `skip` holds (span, facet) pairs to leave open."""
    angs = angs or [2 * math.pi * i / n for i in range(n)]
    n = len(angs)
    vs, rings = [], []
    for r, h in prof:
        if r < 1e-6:
            rings.append([len(vs)])
            vs.append((0, 0, h))
        else:
            rings.append(list(range(len(vs), len(vs) + n)))
            vs += [(r * math.cos(a), r * math.sin(a), h) for a in angs]
    fs, ms = [], []
    for i in range(len(prof) - 1):
        a, b = rings[i], rings[i + 1]
        for k in range(n):
            if (i, k) in skip:
                continue
            j = (k + 1) % n
            if len(a) == 1:
                fs.append((a[0], b[k], b[j]))
            elif len(b) == 1:
                fs.append((a[k], a[j], b[0]))
            else:
                fs.append((a[k], a[j], b[j], b[k]))
            ms.append(mat[i] if isinstance(mat, (list, tuple)) else mat)
    if xf:
        vs = [xf @ Vector(v) for v in vs]
    return vs, fs, ms, rings


def box(x0, x1, y0, y1, z0, z1, mat):
    vs = [(x, y, z) for z in (z0, z1) for y in (y0, y1) for x in (x0, x1)]
    fs = [(0, 1, 3, 2), (4, 5, 7, 6), (0, 1, 5, 4), (2, 3, 7, 6), (0, 2, 6, 4), (1, 3, 7, 5)]
    return part(vs, fs, mat)


def along(p0, p1):
    """A frame with Z from p0 to p1."""
    p0, p1 = Vector(p0), Vector(p1)
    return Matrix.Translation(p0) @ (p1 - p0).to_track_quat("Z", "Y").to_matrix().to_4x4(), (p1 - p0).length


def cyl(p0, p1, r, n, mat, sharp=50, r1=None, cap0=True):
    xf, l = along(p0, p1)
    vs, fs, ms, _ = lathe([(0, 0)] * cap0 + [(r, 0), (r if r1 is None else r1, l), (0, l)], mat, n, xf)
    return part(vs, fs, ms, sharp)


def hull(circles):
    pts = sorted({(round(x + r * math.cos(i * math.pi / 6), 3), round(z + r * math.sin(i * math.pi / 6), 3))
                  for x, z, r in circles for i in range(12)})
    cross = lambda o, a, b: (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    out = []
    for seq in (pts, pts[::-1]):
        h = []
        for p in seq:
            while len(h) >= 2 and cross(h[-2], h[-1], p) <= 1e-6:
                h.pop()
            h.append(p)
        out += h[:-1]
    return out


def plates(circles):
    """A pair of flat bracket plates around the given (x, z, r) circles."""
    poly = hull(circles)
    n = len(poly)
    obs = []
    for s in (-1, 1):
        vs = [(x, s * y, z) for y in L.PLATE for x, z in poly]
        fs = [(i, (i + 1) % n, n + (i + 1) % n, n + i) for i in range(n)] + [tuple(range(n)), tuple(range(n, 2 * n))]
        obs.append(part(vs, fs, "enamel", 50))
    return obs


def rivets(pts):
    o, e = L.PLATE[1], L.PLATE[1] + 1.6
    return [cyl((x, s * o, z), (x, s * e, z), 3.4, 8, "zinc", 100, r1=2.2, cap0=False) for x, z in pts for s in (-1, 1)]


def wingnut(x, z, turn):
    """On the -Y side of the plates, with a bolt head on the other."""
    y = -L.PLATE[1]
    obs = [cyl((x, y, z), (x, y - 7, z), 5.5, 6, "zinc", r1=4.2, cap0=False),
           cyl((x, y - 7, z), (x, y - 9, z), 2.4, 6, "zinc"),
           cyl((x, -y, z), (x, -y + 3.2, z), 5.2, 6, "zinc", cap0=False)]
    for s in (-1, 1):
        vs = [(s * 3.5, -1.5, -1), (s * 15, -6, -1), (s * 16, -12, -1), (s * 12, -12.5, -1), (s * 3.5, -6.5, -1)]
        vs = vs + [(a, b, 1) for a, b, _ in vs]
        fs = [(i, (i + 1) % 5, 5 + (i + 1) % 5, 5 + i) for i in range(5)] + [(0, 1, 2, 3, 4), (5, 6, 7, 8, 9)]
        xf = Matrix.Translation((x, y, z)) @ Matrix.Rotation(math.radians(turn), 4, "Y")
        obs.append(part([xf @ Vector(v) for v in vs], fs, "zinc"))
    return obs


def spring(a, b):
    """Two springs, one on each side, from anchor a to pin b (x, z)."""
    obs = [cyl((p[0], -L.SPRING_Y - 2.5, p[1]), (p[0], L.SPRING_Y + 2.5, p[1]), 1.8, 6, "zinc") for p in (a, b)]
    for s in (-1, 1):
        p0, p1 = Vector((a[0], s * L.SPRING_Y, a[1])), Vector((b[0], s * L.SPRING_Y, b[1]))
        d = (p1 - p0).normalized()
        q0, q1 = p0 + d * 11, p1 - d * 11
        xf, l = along(q0, q1)
        vs, fs, ms, _ = lathe([(0, 0), (L.SPRING_R, 0), (L.SPRING_R, l), (0, l)], "spring", 10, xf)
        aux = [0.0] + [0.0] * 10 + [l] * 10 + [l]
        obs.append(part(vs, fs, ms, 50, aux))
        obs += [cyl(p0, q0 + d, 0.9, 4, "zinc", 100), cyl(q1 - d, p1, 0.9, 4, "zinc", 100)]
    return obs


def rods(z0, z1):
    h = L.ROD / 2
    return [box(s * L.GAP - h, s * L.GAP + h, -h, h, z0, z1, "enamel") for s in (-1, 1)]


def cable():
    """The cable as rings of points in the Base frame, cut up by owner."""
    U = lambda x, z: (L.to_base("Arm_Upper", x, z)[0], 0, L.to_base("Arm_Upper", x, z)[1])
    W = lambda x, z: (L.to_base("Arm_Lower", x, z)[0], 0, L.to_base("Arm_Lower", x, z)[1])
    S = lambda x, z: (L.to_base("Shade", x, z)[0], 0, L.to_base("Shade", x, z)[1])
    E = lambda x, z: (L.frames()["Arm_Upper"][0][0] + x, 0, L.frames()["Arm_Upper"][0][1] + z)
    on = L.GAP + L.ROD / 2 + L.CABLE_R
    r = L.CABLE_R + 0.2
    A = L.ARM
    ctl = [
        ("Arm_Upper", S(34, 15)), ("Arm_Upper", S(20, 19)), ("Arm_Upper", S(-2, 34)), ("Arm_Upper", U(-34, A - 42)),
        ("Arm_Upper", U(-on - 3, A - 82)), ("Arm_Upper", U(-on, A - 105)), ("Arm_Upper", U(-on, 180)),
        ("Arm_Upper", U(-on, 85)), ("Arm_Lower", U(-on - 3, 62)), ("Arm_Lower", E(8, 40)), ("Arm_Lower", E(-30, 30)),
        ("Arm_Lower", E(-46, -4)), ("Arm_Lower", E(-36, -46)), ("Arm_Lower", W(-on - 3, A - 92)),
        ("Arm_Lower", W(-on, A - 115)), ("Arm_Lower", W(-on, 200)), ("Arm_Lower", W(-on, 85)),
        ("Base", W(-on - 4, 60)), ("Base", (-58, 0, 100)), ("Base", (-92, 0, 58)), ("Base", (-108, 0, 22)),
        ("Base", (-117, 0, 7)), ("Base", (-128, 2, r)), ("Base", L.from_lamp(-91, 101, r)), ("Base", L.from_lamp(-95, 116.5, r)),
    ]
    P = [Vector(p) for _, p in ctl]
    pts, own = [], []
    for i in range(len(P) - 1):
        a, b, c, d = P[max(i - 1, 0)], P[i], P[i + 1], P[min(i + 2, len(P) - 1)]
        k = max(1, round((c - b).length / 12))
        if (b - a).length > 1 and (d - c).length > 1 and (b - a).angle(c - b) < 0.02 and (c - b).angle(d - c) < 0.02:
            k = 1
        for j in range(k + (i == len(P) - 2)):
            t = j / k
            p = 0.5 * ((2 * b) + (-a + c) * t + (2 * a - 5 * b + 4 * c - d) * t * t + (-a + 3 * b - 3 * c + d) * t ** 3)
            p.z = max(p.z, r)
            pts.append(p)
            own.append(ctl[i][0])
    n, rings, nrm = 6, [], None
    for i, p in enumerate(pts):
        t = (pts[min(i + 1, len(pts) - 1)] - pts[max(i - 1, 0)]).normalized()
        nrm = t.orthogonal().normalized() if nrm is None else (nrm - t * nrm.dot(t)).normalized()
        bi = t.cross(nrm)
        rings.append([p + L.CABLE_R * (math.cos(2 * math.pi * k / n) * nrm + math.sin(2 * math.pi * k / n) * bi) for k in range(n)])
    out = {}
    for i, ring in enumerate(rings):
        out.setdefault(own[i], []).append(ring)
        if i and own[i - 1] != own[i]:
            out[own[i - 1]].append(ring)
    return out


def cable_part(name):
    rings = cable()[name]
    n, m = len(rings[0]), len(rings)
    vs = [p for ring in rings for p in ring]
    if name != "Base":
        vs = [Vector((*L.from_base(name, p.x, p.z), p.y)).xzy for p in vs]
    fs = [(i * n + k, i * n + (k + 1) % n, (i + 1) * n + (k + 1) % n, (i + 1) * n + k) for i in range(m - 1) for k in range(n)]
    fs += [tuple(range(n)), tuple(range((m - 1) * n, m * n))]
    return part(vs, fs, "cable", 80)


# ---------------------------------------------------------------- parts

def base():
    vs, fs, ms, _ = lathe(L.BASE, ["black"] + ["enamel"] * 9, 32)
    P = L.PIVOT_Z
    obs = [part(vs, fs, ms, 50),
           cyl((0, 0, 50), (0, 0, P - 24), 6, 10, "zinc"),
           box(-8, 8, -L.PLATE[0], L.PLATE[0], P - 26, P - 7, "enamel")]
    piv = [L.to_base("Arm_Lower", s * L.GAP, L.END_BASE) for s in (-1, 1)]
    tab = (L.BASE_TAB[0], P + L.BASE_TAB[1])
    obs += plates([(x, z, 8) for x, z in piv] + [(0, P - 18, 8), (*tab, 5)])
    obs += rivets(piv + [(0, P - 18)])
    obs.append(cable_part("Base"))
    return join(obs, "Base")


def arm_lower():
    A = L.ARM
    rel = L.UPPER - L.LEAN
    up = lambda x, z: (L.rot(rel, x, z)[0], A + L.rot(rel, x, z)[1])
    obs = rods(L.END_BASE - 7, A - L.END_ELBOW + 7)
    low = [(s * L.GAP, A - L.END_ELBOW) for s in (-1, 1)]
    upp = [up(s * L.GAP, L.START_UPPER) for s in (-1, 1)]
    tab = up(*L.ELBOW_TAB)
    obs += plates([(x, z, 8) for x, z in low + upp] + [(*tab, 5)])
    obs += rivets(low + upp)
    obs += wingnut(up(0, 8)[0], up(0, 8)[1], 25)
    pv = L.frames()["Arm_Lower"][0]
    anchor = L.from_base("Arm_Lower", pv[0] + L.BASE_TAB[0], pv[1] + L.BASE_TAB[1])
    obs += spring(anchor, (-L.GAP, L.SPRING_PIN))
    obs.append(cable_part("Arm_Lower"))
    return join(obs, "Arm_Lower")


def arm_upper():
    A = L.ARM
    obs = rods(L.START_UPPER - 7, A - L.END_SHADE + 7)
    end = [(s * L.GAP, A - L.END_SHADE) for s in (-1, 1)]
    obs += plates([(x, z, 8) for x, z in end] + [(0, A, 7.5)])
    obs += rivets(end)
    obs += spring(L.ELBOW_TAB, (L.GAP, L.SPRING_PIN))
    obs.append(cable_part("Arm_Upper"))
    return join(obs, "Arm_Upper")


def slot_angles():
    per, hw = 360 / L.SLOTS, L.SLOT_DEG / 2
    out = []
    for j in range(L.SLOTS):
        c = (j + 0.5) * per
        out += [c - hw, c + hw, c + per / 2]
    return [math.radians(a) for a in out]


def shade():
    T, R, ro = L.SH_LEN, L.SH_RIM, L.neck_r
    t0, t1 = L.SLOT_T
    w = 1.2
    prof = [(0, 0), (23.5, 0), (27, 4.5), (ro(t0), t0), (ro(t1), t1), (30.5, 70), (33, 73.5),
            (R - 1.5, T - 10), (R, T - 7.5), (R, T),
            (R - w, T), (R - 3, T - 9.5), (32, 75), (29.3, 70), (ro(t1) - w, t1), (ro(t0) - w, t0),
            (27.3, 30), (0, 30)]
    mat = ["enamel"] * 9 + ["white"] * 8
    angs = slot_angles()
    n = len(angs)
    skip = {(i, 3 * j) for i in (3, 14) for j in range(L.SLOTS)}
    xf = Matrix.Translation((L.SH_OFF, 0, L.SH_TOP)) @ Matrix.Scale(-1, 4, (0, 0, 1))
    vs, fs, ms, rg = lathe(prof, mat, xf=xf, angs=angs, skip=skip)
    for j in range(L.SLOTS):
        k, k1 = 3 * j, 3 * j + 1
        fs += [(rg[3][k], rg[3][k1], rg[15][k1], rg[15][k]), (rg[4][k], rg[4][k1], rg[14][k1], rg[14][k]),
               (rg[3][k], rg[4][k], rg[14][k], rg[15][k]), (rg[3][k1], rg[4][k1], rg[14][k1], rg[15][k1])]
        ms += ["white"] * 4
    obs = [part(vs, fs, ms, 50)]
    sock = Matrix.Translation((L.SH_OFF, 0, L.SH_TOP - 54))
    v2, f2, m2, _ = lathe([(17, 24), (17, 0), (13.5, 0), (13.5, 12), (0, 12)], ["zinc", "zinc", "black", "black"], 12, sock)
    obs.append(part(v2, f2, m2, 50))
    # switch on the cap, the stud to the pivot, its nut and barrel
    obs.append(cyl((L.SH_OFF, 0, L.SH_TOP - 0.5), (L.SH_OFF, 0, L.SH_TOP + 11), 7.5, 12, "black", 25, r1=6.8, cap0=False))
    x = L.SH_OFF - ro(L.SH_TOP) + 0.8
    obs.append(cyl((0, 0, 0), (x, 0, 0), 4, 8, "zinc"))
    obs.append(cyl((x - 9, 0, 0), (x - 2, 0, 0), 7.5, 6, "zinc"))
    obs.append(cyl((x - 2, 0, 0), (x, 0, 0), 9.5, 12, "enamel"))
    obs.append(cyl((0, -L.PLATE[0], 0), (0, L.PLATE[0], 0), 6, 10, "zinc"))
    obs += wingnut(0, 0, -30)
    return join(obs, "Shade")


def bulb():
    c, r = L.BULB_T, L.BULB_R
    prof = [(0, 42), (12.5, 42), (12.5, 56), (15, 62), (21, 72), (26.5, 81), (29.5, 90), (r, c), (29, 102),
            (25.5, 110.5), (20, 117.5), (12, 122.7), (0, c + r)]
    vs, fs, ms, _ = lathe([(a, c - t) for a, t in prof], "white", 20)
    ob = part(vs, fs, ms, 180)
    ob.name = ob.data.name = "Bulb"
    return ob


# ---------------------------------------------------------------- stages

def unwrap(obs):
    bpy.ops.object.select_all(action="DESELECT")
    for o in obs:
        o.select_set(True)
        o.data.uv_layers.new(name="UVMap")
        o.data.uv_layers.active = o.data.uv_layers["UVMap"]
    bpy.context.view_layer.objects.active = obs[0]
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.smart_project(angle_limit=math.radians(66), island_margin=0.0, scale_to_bounds=False)
    bpy.ops.uv.select_all(action="SELECT")
    bpy.ops.uv.average_islands_scale()
    bpy.ops.object.mode_set(mode="OBJECT")
    for o in obs:
        scale_islands(o)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.select_all(action="SELECT")
    bpy.ops.uv.pack_islands(rotate=True, rotate_method="AXIS_ALIGNED", scale=True, margin_method="FRACTION", margin=0.003, shape_method="CONCAVE")
    bpy.ops.object.mode_set(mode="OBJECT")


def scale_islands(o):
    """Give each face a texel density that fits how closely it is looked at."""
    me = o.data
    uv = np.zeros(len(me.loops) * 2)
    me.uv_layers["UVMap"].data.foreach_get("uv", uv)
    uv = uv.reshape(-1, 2)
    f = {"spring": 1.5, "black": 0.6, "white": 0.9, "zinc": 0.8, "cable": 0.45}
    f["enamel"] = 0.75 if o.name.startswith("Arm") else 1.0
    for p in me.polygons:
        k = f[MATS[p.material_index]]
        for li in p.loop_indices:
            uv[li] *= k
    me.uv_layers["UVMap"].data.foreach_set("uv", uv.ravel())


def dump(obs):
    """Triangles in UV space, with positions in mm, for make_textures.py."""
    out = {k: [] for k in ("uv", "pos", "nrm", "mat", "obj", "aux")}
    for oi, o in enumerate(obs):
        me = o.data
        me.calc_loop_triangles()
        co = np.zeros(len(me.vertices) * 3)
        me.vertices.foreach_get("co", co)
        co = co.reshape(-1, 3) * 1000
        uv, aux = np.zeros(len(me.loops) * 2), np.zeros(len(me.loops) * 2)
        me.uv_layers["UVMap"].data.foreach_get("uv", uv)
        me.uv_layers["aux"].data.foreach_get("uv", aux)
        uv, aux = uv.reshape(-1, 2), aux.reshape(-1, 2)
        for t in me.loop_triangles:
            out["uv"].append(uv[list(t.loops)])
            out["aux"].append(aux[list(t.loops), 0])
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
    for o in bpy.data.objects:
        if o not in dup:
            o.hide_render = True
    bpy.context.view_layer.update()
    j = join(dup, "AO")
    img = bpy.data.images.new("ao", AO, AO, float_buffer=True)
    mat = bpy.data.materials.new("ao")
    mat.use_nodes = True
    nd = mat.node_tree.nodes.new("ShaderNodeTexImage")
    nd.image = img
    mat.node_tree.nodes.active = nd
    j.data.materials.clear()
    j.data.materials.append(mat)
    j.data.polygons.foreach_set("material_index", [0] * len(j.data.polygons))
    sc.render.engine = "CYCLES"
    sc.cycles.samples = 128
    sc.world = sc.world or bpy.data.worlds.new("w")
    sc.world.light_settings.distance = 0.08
    j.select_set(True)
    bpy.context.view_layer.objects.active = j
    bpy.ops.object.bake(type="AO", margin=4)
    a = np.zeros(AO * AO * 4, np.float32)
    img.pixels.foreach_get(a)
    np.save(os.path.join(WORK, "ao.npy"), a.reshape(AO, AO, 4)[..., 0])
    bpy.data.objects.remove(j)
    for o in bpy.data.objects:
        o.hide_render = False


def geo():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.scene.unit_settings.system = "METRIC"
    root = bpy.data.objects.new("Lamp", None)
    bpy.context.collection.objects.link(root)
    root.empty_display_size = 0.05
    fr = L.frames()
    nodes = {"Base": base(), "Arm_Lower": arm_lower(), "Arm_Upper": arm_upper(), "Shade": shade(), "Bulb": bulb()}
    for o in nodes.values():
        o.data.transform(Matrix.Scale(0.001, 4))
    chain = ["Base", "Arm_Lower", "Arm_Upper", "Shade"]
    nodes["Base"].parent = root
    nodes["Base"].rotation_euler = (0, 0, math.radians(L.SWIVEL))
    turn = {"Base": 0.0}
    for prev, name in zip(chain, chain[1:]):
        o = nodes[name]
        o.parent = nodes[prev]
        (x, z), a = fr[name]
        if prev == "Base":
            o.location = (x / 1000, 0, z / 1000)
        else:
            lx, lz = L.from_base(prev, x, z)
            o.location = (lx / 1000, 0, lz / 1000)
        o.rotation_euler = (0, math.radians(a - turn[prev]), 0)
        turn[name] = a
    nodes["Bulb"].parent = nodes["Shade"]
    nodes["Bulb"].location = (L.SH_OFF / 1000, 0, (L.SH_TOP - L.BULB_T) / 1000)
    obs = [nodes[n] for n in chain]
    unwrap(obs)
    bpy.context.view_layer.update()
    n = dump(obs)
    nb = sum(len(p.vertices) - 2 for p in nodes["Bulb"].data.polygons)
    print("TRIS", n + nb, {o.name: sum(len(p.vertices) - 2 for p in o.data.polygons) for o in nodes.values()})
    for o in nodes.values():
        while len(o.data.uv_layers) and o.data.uv_layers[0].name != "UVMap":
            o.data.uv_layers.remove(o.data.uv_layers[0])
        if "aux" in o.data.uv_layers:
            o.data.uv_layers.remove(o.data.uv_layers["aux"])
    bake_ao(obs)
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(WORK, "geo.blend"))


def materials():
    mat = bpy.data.materials.new("lamp")
    mat.use_nodes = True
    nt = mat.node_tree
    bsdf = nt.nodes["Principled BSDF"]

    def tex(name, cs):
        nd = nt.nodes.new("ShaderNodeTexImage")
        nd.image = bpy.data.images.load(os.path.join(HERE, "textures", name))
        nd.image.colorspace_settings.name = cs
        return nd

    nt.links.new(tex("lamp_basecolor.png", "sRGB").outputs[0], bsdf.inputs["Base Color"])
    orm = tex("lamp_orm.png", "Non-Color")
    sep = nt.nodes.new("ShaderNodeSeparateColor")
    nt.links.new(orm.outputs[0], sep.inputs[0])
    nt.links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
    nt.links.new(sep.outputs["Blue"], bsdf.inputs["Metallic"])
    nm = nt.nodes.new("ShaderNodeNormalMap")
    nt.links.new(tex("lamp_normal.png", "Non-Color").outputs[0], nm.inputs["Color"])
    nt.links.new(nm.outputs[0], bsdf.inputs["Normal"])
    grp = bpy.data.node_groups.new("glTF Material Output", "ShaderNodeTree")
    grp.interface.new_socket("Occlusion", in_out="INPUT", socket_type="NodeSocketFloat")
    g = nt.nodes.new("ShaderNodeGroup")
    g.node_tree = grp
    nt.links.new(sep.outputs["Red"], g.inputs["Occlusion"])

    glow = bpy.data.materials.new("bulb")
    glow.use_nodes = True
    b = glow.node_tree.nodes["Principled BSDF"]
    warm = (1.0, 0.76, 0.43, 1.0)  # a 2700 K lamp as it looks when lit, not its chromaticity
    b.inputs["Base Color"].default_value = warm
    b.inputs["Emission Color"].default_value = warm
    b.inputs["Emission Strength"].default_value = 1.0
    b.inputs["Roughness"].default_value = 0.4
    return mat, glow


def final():
    bpy.ops.wm.open_mainfile(filepath=os.path.join(WORK, "geo.blend"))
    mat, glow = materials()
    for o in bpy.data.objects:
        if o.type != "MESH":
            continue
        o.data.materials.clear()
        o.data.materials.append(glow if o.name == "Bulb" else mat)
        o.data.polygons.foreach_set("material_index", [0] * len(o.data.polygons))
        bm = bmesh.new()
        bm.from_mesh(o.data)
        bmesh.ops.triangulate(bm, faces=bm.faces)
        bm.to_mesh(o.data)
        bm.free()
    bpy.ops.outliner.orphans_purge(do_recursive=True)
    bpy.ops.export_scene.gltf(filepath=os.path.join(HERE, "lamp.glb"), export_format="GLB", export_tangents=True,
                              export_animations=False, export_yup=True, export_image_format="AUTO", export_cameras=False, export_lights=False)
    path = os.path.join(HERE, "lamp.blend")
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=path)
    bpy.ops.file.make_paths_relative()
    bpy.ops.wm.save_as_mainfile(filepath=path)


{"geo": geo, "final": final}[STAGE]()
