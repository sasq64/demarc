"""Build the 1352 mouse. Run through build.sh:
  blender -b --python-exit-code 1 -P build_a1352.py -- geo|final <workdir>"""

import math
import os
import sys

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree
from mathutils.interpolate import poly_3d_calc

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import layout as L

STAGE, WORK = sys.argv[sys.argv.index("--") + 1:][:2]
MATS = "case under groove button dark port pad ball screw".split()
M = {n: i for i, n in enumerate(MATS)}
SEG = 6  # of a corner
AO_SIZE = 1024


def new_obj(name, verts, faces, mat, recalc=True):
    me = bpy.data.meshes.new(name)
    me.from_pydata([tuple(v) for v in verts], [], faces)
    for n in MATS:
        me.materials.append(bpy.data.materials.get(n) or bpy.data.materials.new(n))
    ids = mat if isinstance(mat, (list, tuple)) else [M[mat]] * len(faces)
    me.polygons.foreach_set("material_index", ids)
    ob = bpy.data.objects.new(name, me)
    bpy.context.collection.objects.link(ob)
    if recalc:
        bm = bmesh.new()
        bm.from_mesh(me)
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        bm.to_mesh(me)
        bm.free()
    return ob


def rect(x0, x1, y0, y1, r, seg=SEG, nx=3, ny=5):
    """A rounded rectangle, counter-clockwise from its right side's front end:
    always the same number of points."""
    pts = []
    for cx, cy, a in ((x1 - r, y1 - r, 0), (x0 + r, y1 - r, 90), (x0 + r, y0 + r, 180), (x1 - r, y0 + r, 270)):
        pts.append([(cx + r * math.cos(math.radians(a + 90 * i / seg)), cy + r * math.sin(math.radians(a + 90 * i / seg))) for i in range(seg + 1)])
    out = []
    for i in range(4):
        out += pts[i]
        a, b = pts[i][-1], pts[(i + 1) % 4][0]
        n = nx if i % 2 == 0 else ny
        out += [(a[0] + (b[0] - a[0]) * k / n, a[1] + (b[1] - a[1]) * k / n) for k in range(1, n)]
    return out


def loft(name, rings, mats, cap0=None, cap1=None):
    """Bands between rings of (x, y, z), each band with a material."""
    n = len(rings[0])
    vs = [v for r in rings for v in r]
    fs, ids = [], []
    for k in range(len(rings) - 1):
        for i in range(n):
            j = (i + 1) % n
            fs.append((k * n + i, k * n + j, (k + 1) * n + j, (k + 1) * n + i))
            ids.append(M[mats[k]])
    for cap, base in ((cap0, 0), (cap1, (len(rings) - 1) * n)):
        if cap:
            fs.append(tuple(range(base, base + n)))
            ids.append(M[cap])
    return new_obj(name, vs, fs, ids)


def orient(ob, up):
    """Point an open piece's last face to a side."""
    bm = bmesh.new()
    bm.from_mesh(ob.data)
    bm.faces.ensure_lookup_table()
    if bm.faces[-1].normal.dot(Vector(up)) < 0:
        bmesh.ops.reverse_faces(bm, faces=bm.faces)
    bm.to_mesh(ob.data)
    bm.free()
    return ob


def fillet(a, b, c, d, n):
    """Around the corner b, from d before it to d after it."""
    a, b, c = (Vector(p) for p in (a, b, c))
    p, q = b + (a - b).normalized() * min(d, (a - b).length * .48), b + (c - b).normalized() * min(d, (c - b).length * .48)
    out = []
    for i in range(n + 1):
        t = i / n
        out.append((p * (1 - t) ** 2 + b * 2 * t * (1 - t) + q * t * t)[:])
    return out


def columns_to_rings(cols):
    return [[c[i] for c in cols] for i in range(len(cols[0]))]


def join(obs, name):
    bpy.ops.object.select_all(action="DESELECT")
    for o in obs:
        o.select_set(True)
    bpy.context.view_layer.objects.active = obs[0]
    if len(obs) > 1:
        bpy.ops.object.join()
    obs[0].name = obs[0].data.name = name
    return obs[0]


def cut(ob, cutter):
    m = ob.modifiers.new("b", "BOOLEAN")
    m.operation, m.object, m.solver, m.use_self = "DIFFERENCE", cutter, "EXACT", True
    m.material_mode = "INDEX"
    bpy.ops.object.select_all(action="DESELECT")
    bpy.context.view_layer.objects.active = ob
    ob.select_set(True)
    bpy.ops.object.modifier_apply(modifier=m.name)
    bpy.data.objects.remove(cutter)


# ---------------------------------------------------------------- case

def shell():
    """One loft from the plateau out over the edge and in again to the floor."""
    out = rect(-L.W, L.W, -L.Y, L.Y, L.CORNER)
    a, y0, z0 = L.REAR
    b, y1, z1 = L.KINK
    hip = rect(-a, a, y0, y1, .8)
    inner = rect(-a + 4, a - 4, y0 + 4, y1 - 4, .8)
    cols = []
    for (ox, oy), (hx, hy), (ix, iy) in zip(out, hip, inner):
        low, lip, top, mid = (ox, oy, .3), (ox * .995, oy * .997, L.LIP), (hx, hy, L.plateau(hy)), (ix, iy, L.plateau(iy))
        cols.append([mid] + fillet(mid, top, lip, 1.2, 4) + fillet(top, lip, low, 1.3, 3) + [low])
    rings = columns_to_rings(cols)
    mats = ["case"] * (len(rings) - 1)

    def ring(d, z, mat):
        rings.append([(x, y, z) for x, y in rect(-L.W + d, L.W - d, -L.Y + d, L.Y - d, L.CORNER - d)])
        mats.append(mat)

    ring(.7, .22, "groove")
    ring(.7, -.22, "groove")
    ring(0, -.3, "groove")
    # The flange, the tub's wall and its floor
    base = rect(-L.W + 3.4, L.W - 3.4, -L.Y + 2.9, L.Y - 4.0, 4.2)
    cols = []
    for (ox, oy), (bx, by) in zip(out, base):
        d = L.tub(by)
        k = L.tub(by) / L.TUB[1]
        fx = bx * (1 - 1.7 * k / (L.W - 3.4))
        fy = by + 5.3 * k * min(1, max(0, (-by - 38) / 14))
        edge, foot, flo = (ox * .996, oy * .997, -L.FLANGE), (bx, by, -L.FLANGE), (fx, fy, L.floor(fy))
        inn = (fx * .8, fy * .9, L.floor(fy * .9))
        cols.append(fillet((ox, oy, -.3), edge, foot, .9, 3) + [foot] + fillet(foot, flo, inn, min(1.6, .45 * d), 3) + [inn])
    r2 = columns_to_rings(cols)
    rings += r2
    mats += ["case"] * 4 + ["case"] + ["under"] * (len(r2) - 5)
    return loft("case", rings, mats, "case", "under")


def prism(pts, z0, z1, side, bottom):
    """Cuts from above z1 down to z0."""
    return loft("c", [[(x, y, z0) for x, y in pts], [(x, y, z1) for x, y in pts]], [side], bottom, side)


def on_floor(x, y, h):
    """A place under the mouse, h out from its floor; x as seen from below."""
    n = Vector((0, -math.sin(L.REST), -math.cos(L.REST)))
    return Vector((-x, y, L.floor(y))) + n * h


def floor_loft(outlines, mats, cap0=None, cap1=None):
    """Rings of (points seen from below, height)."""
    return loft("e", [[on_floor(x, y, h) for x, y in pts] for pts, h in outlines], mats, cap0, cap1)


def polar(r, n=64, c=L.RING, turn=0.0):
    return [(c[0] + r * math.sin(turn + 2 * math.pi * i / n), c[1] + r * math.cos(turn + 2 * math.pi * i / n)) for i in range(n)]


def drop(grow=0.0, n=64):
    """The raised field around the ball, by angle as polar does: the hull of a
    circle and of a wider arc to the rear."""
    pts = [(L.RING_R * math.sin(t), L.RING_R * math.cos(t)) for t in np.linspace(0, 2 * math.pi, 720)]
    lim = math.radians(L.TAIL_ANGLE)
    pts += [(L.RING_TAIL * math.sin(t), -L.RING_TAIL * math.cos(t)) for t in np.linspace(-lim, lim, 90)]
    out = []
    for i in range(n):
        a = 2 * math.pi * i / n
        # The support function's inverse: the hull is where all supports hold
        best = 1e9
        for k in np.linspace(-1.2, 1.2, 97):
            u = (math.sin(a + k), math.cos(a + k))
            best = min(best, max(p[0] * u[0] + p[1] * u[1] for p in pts) / math.cos(k))
        out.append((L.RING[0] + (best + grow) * math.sin(a), L.RING[1] + (best + grow) * math.cos(a)))
    return out


def arc_pad(d=0.0):
    """The rear pad: a bent strip with round ends."""
    r0, r1, half = L.ARC
    m, e = (r0 + r1) / 2, (r1 - r0) / 2 - d
    lim = math.radians(half) - (r1 - r0) / 2 / m
    pts = [(m + e, t) for t in np.linspace(-lim, lim, 15)]
    out = [(r * math.sin(t), -r * math.cos(t)) for r, t in pts]
    for s in np.linspace(0, math.pi, 9)[1:-1]:
        out.append(((m + e * math.cos(s)) * math.sin(lim) + e * math.sin(s) * math.cos(lim), -(m + e * math.cos(s)) * math.cos(lim) + e * math.sin(s) * math.sin(lim)))
    out += [((m - e) * math.sin(t), -(m - e) * math.cos(t)) for t in np.linspace(lim, -lim, 15)]
    for s in np.linspace(math.pi, 0, 9)[1:-1]:
        out.append((-((m + e * math.cos(s)) * math.sin(lim) + e * math.sin(s) * math.cos(lim)), -(m + e * math.cos(s)) * math.cos(lim) + e * math.sin(s) * math.sin(lim)))
    return [(x + L.RING[0], y + L.RING[1]) for x, y in out]


def frect(hw, y0, y1, r):
    return rect(-hw, hw, y0, y1, r, 3, 2, 1)


def weigh(ob):
    bpy.context.view_layer.objects.active = ob
    m = ob.modifiers.new("wn", "WEIGHTED_NORMAL")
    m.keep_sharp, m.weight = True, 80
    bpy.ops.object.modifier_apply(modifier="wn")


def uncut_normals(ob, ref):
    """Take the normals of what the cuts left from the shell before them, whose
    long thin triangles would else shade it."""
    me, rm = ob.data, ref.data
    rm.calc_loop_triangles()
    tris = [tuple(t.vertices) for t in rm.loop_triangles]
    tree = BVHTree.FromPolygons([v.co for v in rm.vertices], tris)
    old = [Vector(n.vector) for n in rm.corner_normals]
    new = [Vector(n.vector) for n in me.corner_normals]
    for p in me.polygons:
        at, n, i, d = tree.find_nearest(p.center)
        if d > .02 / 1000 or n.dot(p.normal) < .97:
            continue
        t = rm.loop_triangles[i]
        q = [rm.vertices[v].co for v in t.vertices]
        for li in p.loop_indices:
            c = me.vertices[me.loops[li].vertex_index].co
            at, _, j, _ = tree.find_nearest(c.lerp(p.center, .02))
            t = rm.loop_triangles[j]
            q = [rm.vertices[v].co for v in t.vertices]
            w = poly_3d_calc(q, at)
            new[li] = sum((old[l] * k for l, k in zip(t.loops, w)), Vector()).normalized()
    # The cuts through the floor's flat parts leave thin triangles too
    down = (on_floor(0, 0, 1) - on_floor(0, 0, 0)).normalized()
    for p in me.polygons:
        if p.normal.dot(down) > .9999:
            for li in p.loop_indices:
                new[li] = down
    me.normals_split_custom_set(new)


def body():
    ob = shell()
    ref = ob.copy()
    ref.data = ob.data.copy()
    ref.name = "Uncut"
    bpy.context.collection.objects.link(ref)
    finish(ref)
    # The tab with the screws, level with the floor up to the front
    hw, y0 = L.TAB
    y1 = L.Y - .25
    z = lambda y: L.floor(y) - .02
    tab = loft("c", [[(x, y, -L.FLANGE + .6) for x, y in ((-hw, y0), (hw, y0), (hw, y1), (-hw, y1))], [(x, y, z(y)) for x, y in ((-hw, y0), (hw, y0), (hw, y1), (-hw, y1))]],
               ["under"], "under", "under")
    m = ob.modifiers.new("b", "BOOLEAN")
    m.operation, m.object, m.solver, m.material_mode = "UNION", tab, "EXACT", "INDEX"
    bpy.context.view_layer.objects.active = ob
    bpy.ops.object.modifier_apply(modifier=m.name)
    bpy.data.objects.remove(tab)

    cuts = []
    x0, x1, y0, y1 = L.OPENING
    for a, b in ((x0, x1), (-x1, -x0)):
        cuts.append(prism(rect(a, b, y0, y1, 1.9, 4, 1, 1), 4.5, 25.0, "case", "dark"))
    w, h = L.PORT
    cuts.append(new_obj("c", [(x, y, z) for y in (L.Y - 1.1, L.Y + 3) for x, z in ((-w, -h), (w, -h), (w, h), (-w, h))],
                        [(0, 1, 2, 3), (4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)], [M["port"]] + [M["case"]] * 5))
    for x in L.SCREWS:
        cuts.append(floor_loft([(polar(L.SCREW_R, 18, (x, L.SCREW_Y)), -2.2), (polar(L.SCREW_R, 18, (x, L.SCREW_Y)), 3)], ["under"], "dark", "under"))
    cuts.append(floor_loft([(polar(13), -7.0), (polar(13), 3)], ["dark"], "dark", "dark"))
    cut(ob, join(cuts, "cut"))

    bm = bmesh.new()
    bm.from_mesh(ob.data)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=0.01)
    bmesh.ops.dissolve_degenerate(bm, dist=0.01, edges=bm.edges)
    # Light is per vertex in the app: no triangle may span the whole top or floor
    for axis, steps in ((1, (-38, -14, 0, 10)), (0, (-11, 0, 11))):
        for s in steps:
            no, co = [0, 0, 0], [0, 0, 0]
            no[axis], co[axis] = 1, s
            geom = [f for f in bm.faces if abs(f.normal.z) > .9 and f.calc_area() > 60]
            geom += list({e for f in geom for e in f.edges} | {v for f in geom for v in f.verts})
            bmesh.ops.bisect_plane(bm, geom=geom, dist=0.02, plane_co=co, plane_no=no)
    bmesh.ops.triangulate(bm, faces=bm.faces, ngon_method="EAR_CLIP")
    bmesh.ops.dissolve_degenerate(bm, dist=0.01, edges=bm.edges)
    bmesh.ops.triangulate(bm, faces=bm.faces)
    bm.to_mesh(ob.data)
    bm.free()

    down = on_floor(0, 0, 1) - on_floor(0, 0, 0)
    ex = []
    # The field around the ball, its lid and the well
    ex.append(floor_loft([(drop(.25), -.05), (drop(0), L.BOSS - .15), (drop(-.2), L.BOSS), (polar(L.DISC_R + .12), L.BOSS), (polar(L.DISC_R + .1), L.BOSS - .4),
                          (polar(L.DISC_R - .1), L.BOSS - .4), (polar(L.DISC_R - .12), L.BOSS), (polar(L.HOLE_R + .5), L.BOSS), (polar(L.HOLE_R + .1), L.BOSS - .2),
                          (polar(L.HOLE_R), L.BOSS - .6), (polar(L.HOLE_R), -2.5)], ["under"] * 3 + ["dark"] * 3 + ["under"] * 4))
    fix_out(ex[-1], down, 3)
    rings = []
    for a in (62, 48, 34, 20, 8):
        t = math.radians(a)
        rings.append((polar(L.BALL_R * math.sin(t), 24), L.STAND - L.BALL_R + L.BALL_R * math.cos(t)))
    ex.append(orient(floor_loft(rings, ["ball"] * 4, None, "ball"), down))
    # Pads
    ex.append(floor_loft([(frect(L.PAD_FRAME[0], *L.PAD_FRAME[1:], .8), -.05), (frect(L.PAD_FRAME[0] - .1, L.PAD_FRAME[1] + .1, L.PAD_FRAME[2] - .1, .8), L.BOSS - .1),
                          (frect(L.PAD_FRAME[0] - .3, L.PAD_FRAME[1] + .3, L.PAD_FRAME[2] - .3, .7), L.BOSS)], ["under"] * 2, None, "under"))
    orient(ex[-1], down)
    hw, y0, y1 = L.PAD
    ex.append(orient(floor_loft([(frect(hw, y0, y1, .6), L.BOSS - .05), (frect(hw, y0, y1, .6), L.PAD_H - .2), (frect(hw - .2, y0 + .2, y1 - .2, .5), L.PAD_H)], ["pad"] * 2, None, "pad"), down))
    ex.append(orient(floor_loft([(arc_pad(), L.BOSS - .05), (arc_pad(), L.PAD_H - .2), (arc_pad(.2), L.PAD_H)], ["pad"] * 2, None, "pad"), down))
    for x in L.SCREWS:
        c = (x, L.SCREW_Y)
        ex.append(orient(floor_loft([(polar(2.7, 16, c), -2.25), (polar(2.6, 16, c), -1.4), (polar(1.9, 16, c), -1.0)], ["screw"] * 2, None, "screw"), down))

    ob = join([ob] + ex, "Mouse_Body")
    finish(ob)
    return ob


def fix_out(ob, down, band):
    """Turn a loft without caps so that one of its flat bands faces down."""
    n = 64
    if ob.data.polygons[(band - 1) * n].normal.dot(down) < 0:
        ob.data.flip_normals()


def button(side):
    """In place, before its origin goes to the hinge."""
    x0, x1, y0, y1 = L.BUTTON
    t0, t1, u0, u1 = L.BUTTON_TOP
    if side < 0:
        x0, x1, t0, t1 = -x1, -x0, -t1, -t0
    low, top, inn = rect(x0, x1, y0, y1, 1.6, 4, 2, 4), rect(t0, t1, u0, u1, 1.8, 4, 2, 4), rect(t0 + 2.4, t1 - 2.4, u0 + 2.4, u1 - 2.4, .8, 4, 2, 4)
    cols = []
    for (ax, ay), (bx, by), (cx, cy) in zip(low, top, inn):
        b = (bx, by, L.button_z(by))
        s = (ax, ay, L.button_z(by) - 3.0)
        c = (cx, cy, L.button_z(cy))
        cols.append([(ax, ay, 7.0)] + fillet((ax, ay, 7.0), s, b, .8, 2) + fillet(s, b, c, 1.0, 3) + [c])
    rings = columns_to_rings(cols)
    ob = orient(loft("Button_" + ("Right" if side > 0 else "Left"), rings, ["button"] * (len(rings) - 1), None, "button"), (0, 0, 1))
    finish(ob)
    return ob


def finish(ob):
    me = ob.data
    bm = bmesh.new()
    bm.from_mesh(me)
    bmesh.ops.triangulate(bm, faces=bm.faces)
    bm.to_mesh(me)
    bm.free()
    me.polygons.foreach_set("use_smooth", [True] * len(me.polygons))
    me.set_sharp_from_angle(angle=math.radians(35))


# ---------------------------------------------------------------- uv

def density(m, p, n):
    """How closely a triangle is looked at."""
    if m == "button":
        return 1.15 if n.z > -.2 and p.z > .008 else .5
    if m == "under":
        return 1.25
    if m in ("dark", "groove"):
        return .4
    if m == "case" and abs(n.z) < .2 and abs(p.x) < .0215 and .019 < p.y < .048:
        return .35
    return 1.0


def unwrap(obs):
    bpy.ops.object.select_all(action="DESELECT")
    for o in obs:
        o.select_set(True)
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
    bpy.ops.uv.pack_islands(rotate=True, rotate_method="AXIS_ALIGNED", scale=True, margin_method="FRACTION", margin=0.003, shape_method="CONCAVE")
    bpy.ops.object.mode_set(mode="OBJECT")


def scale_islands(o):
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
        f = density(MATS[p.material_index], p.center, p.normal)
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
    out = {k: [] for k in ("uv", "pos", "nrm", "mat")}
    for o in obs:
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
    np.savez(os.path.join(WORK, "tris.npz"), mats=MATS, **{k: np.array(v) for k, v in out.items()})
    return len(out["mat"])


def bake_ao(obs):
    sc = bpy.context.scene
    dup = []
    for o in obs:
        d = o.copy()
        d.data = o.data.copy()
        sc.collection.objects.link(d)
        dup.append(d)
        o.hide_render = True
    j = join(dup, "AO")
    img = bpy.data.images.new("ao", AO_SIZE, AO_SIZE, float_buffer=True)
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
    sc.world.light_settings.distance = 0.02
    bpy.ops.object.select_all(action="DESELECT")
    j.select_set(True)
    bpy.context.view_layer.objects.active = j
    bpy.ops.object.bake(type="AO", margin=6)
    a = np.zeros(AO_SIZE * AO_SIZE * 4, np.float32)
    img.pixels.foreach_get(a)
    np.save(os.path.join(WORK, "ao.npy"), a.reshape(AO_SIZE, AO_SIZE, 4)[..., 0])
    bpy.data.objects.remove(j)
    for o in obs:
        o.hide_render = False


def rest():
    """From the seam's axes to the table's, in metres."""
    m = Matrix.Rotation(-L.REST, 4, "X")
    z = (m @ on_floor(0, 0, L.STAND)).z
    return Matrix.Scale(.001, 4) @ Matrix.Translation((0, 0, -z)) @ m


def geo():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.scene.unit_settings.system = "METRIC"
    obs = [body(), button(-1), button(1)]
    for o in obs:
        o.data.transform(Matrix.Scale(0.001, 4))
    unwrap(obs)
    ref = bpy.data.objects["Uncut"]
    ref.data.transform(Matrix.Scale(0.001, 4))
    for o in obs + [ref]:
        weigh(o)
    uncut_normals(obs[0], ref)
    bpy.data.objects.remove(ref)
    print("TRIS", dump(obs), [(o.name, len(o.data.polygons)) for o in obs])
    bake_ao(obs)
    # Stand it on the table, with the buttons' origins at their hinges
    root = bpy.data.objects.new("Amiga_1352", None)
    root.empty_display_size = .02
    bpy.context.collection.objects.link(root)
    t = rest() @ Matrix.Scale(1000, 4)
    for o, s in zip(obs, (0, -1, 1)):
        o.data.transform(t)
        o.parent = root
        if s:
            h = t @ (Vector((s * L.HINGE[0], L.HINGE[1], L.HINGE[2])) / 1000)
            o.data.transform(Matrix.Translation(-h))
            o.location = h
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(WORK, "geo.blend"))


def material():
    mat = bpy.data.materials.new("A1352")
    mat.use_nodes = True
    nt = mat.node_tree
    bsdf = nt.nodes["Principled BSDF"]

    def tex(name, cs):
        nd = nt.nodes.new("ShaderNodeTexImage")
        nd.image = bpy.data.images.load(os.path.join(HERE, "textures", name))
        nd.image.colorspace_settings.name = cs
        return nd

    nt.links.new(tex("a1352_basecolor.png", "sRGB").outputs[0], bsdf.inputs["Base Color"])
    orm = tex("a1352_orm.png", "Non-Color")
    sep = nt.nodes.new("ShaderNodeSeparateColor")
    nt.links.new(orm.outputs[0], sep.inputs[0])
    nt.links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
    nt.links.new(sep.outputs["Blue"], bsdf.inputs["Metallic"])
    nm = nt.nodes.new("ShaderNodeNormalMap")
    nt.links.new(tex("a1352_normal.png", "Non-Color").outputs[0], nm.inputs["Color"])
    nt.links.new(nm.outputs[0], bsdf.inputs["Normal"])
    grp = bpy.data.node_groups.new("glTF Material Output", "ShaderNodeTree")
    grp.interface.new_socket("Occlusion", in_out="INPUT", socket_type="NodeSocketFloat")
    g = nt.nodes.new("ShaderNodeGroup")
    g.node_tree = grp
    nt.links.new(sep.outputs["Red"], g.inputs["Occlusion"])
    return mat


def click(o):
    """Down, held and up again, as the clip Click_Left or Click_Right."""
    o.rotation_mode = "XYZ"
    for f, a in ((0, 0), (2, -L.PRESS), (5, -L.PRESS), (8, 0)):
        o.rotation_euler.x = a
        o.keyframe_insert("rotation_euler", index=0, frame=f)
    act = o.animation_data.action
    act.name = name = "Click_" + o.name.split("_")[1]
    tr = o.animation_data.nla_tracks.new()
    tr.name = name
    tr.strips.new(name, 0, act).name = name
    o.animation_data.action = None
    o.rotation_euler.x = 0


def final():
    bpy.ops.wm.open_mainfile(filepath=os.path.join(WORK, "geo.blend"))
    mat = material()
    obs = [o for o in bpy.data.objects if o.type == "MESH"]
    bpy.context.scene.render.fps = 60
    bpy.context.scene.frame_start, bpy.context.scene.frame_end = 0, 8
    for o in obs:
        o.data.materials.clear()
        o.data.materials.append(mat)
        o.data.polygons.foreach_set("material_index", [0] * len(o.data.polygons))
        if o.name.startswith("Button"):
            click(o)
    bpy.context.scene.frame_set(0)
    bpy.ops.outliner.orphans_purge(do_recursive=True)
    bpy.ops.export_scene.gltf(filepath=os.path.join(HERE, "a1352.glb"), export_format="GLB", export_tangents=True, export_animations=True,
                              export_animation_mode="NLA_TRACKS", export_force_sampling=False, export_yup=True, export_image_format="AUTO", export_cameras=False, export_lights=False)
    path = os.path.join(HERE, "a1352.blend")
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=path)
    bpy.ops.file.make_paths_relative()
    bpy.ops.wm.save_as_mainfile(filepath=path)


{"geo": geo, "final": final}[STAGE]()
