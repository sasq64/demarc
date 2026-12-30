"""Build the 1950. Run through build.sh:
  blender -b --python-exit-code 1 -P build_1950.py -- geo|final <workdir>"""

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
MATS = "case groove frame rim panel black metal led foot dark label".split()
M = {n: i for i, n in enumerate(MATS)}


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


def loop(hw, z0, z1, r, seg=4, nx=8, nz=6, cut=False, bottom=None):
    """A rounded rectangle in x and z, counter-clockwise seen from the front,
    with its long sides divided: always the same number of points."""
    x0, x1 = (-hw, hw) if not isinstance(hw, tuple) else hw
    pts = []
    for cx, cz, a in ((x1 - r, z1 - r, 0), (x0 + r, z1 - r, 90), (x0 + r, z0 + r, 180), (x1 - r, z0 + r, 270)):
        arc = [(cx + r * math.cos(math.radians(a + 90 * i / seg)), cz + r * math.sin(math.radians(a + 90 * i / seg))) for i in range(seg + 1)]
        if bottom and a >= 180:
            q = (x0 + bottom, z0) if a == 180 else (x1, z0 + bottom)
            p = (x0, z0 + bottom) if a == 180 else (x1 - bottom, z0)
            arc = [tuple(u + (v - u) * i / seg for u, v in zip(p, q)) for i in range(seg + 1)]
        if cut:
            arc = [tuple(p + (q - p) * i / seg for p, q in zip(arc[0], arc[-1])) for i in range(seg + 1)]
        pts.append(arc)
    out = []
    for i in range(4):
        out += pts[i]
        a, b = pts[i][-1], pts[(i + 1) % 4][0]
        n = nx if i % 2 == 0 else nz
        out += [(a[0] + (b[0] - a[0]) * k / n, a[1] + (b[1] - a[1]) * k / n) for k in range(1, n)]
    return out


def hexloop(hw, z0, z1, top, bot, seg=4, nx=8, nz=6):
    """As loop, with straight cuts of (x, z) for corners."""
    (tx, tz), (bx, bz) = top, bot
    ends = (((hw, z1 - tz), (hw - tx, z1)), ((-hw + tx, z1), (-hw, z1 - tz)), ((-hw, z0 + bz), (-hw + bx, z0)), ((hw - bx, z0), (hw, z0 + bz)))
    pts = [[tuple(p + (q - p) * i / seg for p, q in zip(a, b)) for i in range(seg + 1)] for a, b in ends]
    out = []
    for i in range(4):
        out += pts[i]
        a, b = pts[i][-1], pts[(i + 1) % 4][0]
        n = nx if i % 2 == 0 else nz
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


def cylinder(x, z, y0, y1, r, mat, seg=18, r1=None, cap=None, bevel=0.0):
    """Along y, from the panel (y0) outwards, closed at y1."""
    r1 = r if r1 is None else r1
    steps = [(y0, r), (y1 - bevel, r1)] + ([(y1, r1 - bevel)] if bevel else [])
    rings = [[(x + q * math.cos(2 * math.pi * i / seg), y, z + q * math.sin(2 * math.pi * i / seg)) for i in range(seg)] for y, q in steps]
    return orient(loft("e", rings, [mat] * (len(steps) - 1), None, cap or mat))


def orient(ob):
    """An open piece has no inside for recalc to go by: point its cap outwards."""
    bm = bmesh.new()
    bm.from_mesh(ob.data)
    bm.faces.ensure_lookup_table()
    f = bm.faces[-1]
    c = sum((v.co for v in bm.verts), Vector()) / len(bm.verts)
    if f.normal.dot(f.calc_center_median() - c) < 0:
        bmesh.ops.reverse_faces(bm, faces=bm.faces)
    bm.to_mesh(ob.data)
    bm.free()
    return ob


def block(x0, x1, y0, y1, z0, z1, mat, r=0.8, front=-1, seg=2, inset=(0, 0, 0, 0), nx=1):
    """A box without its hidden side, whose edges at the visible one are
    rounded. front is the side of y that shows; inset is how much further out
    the hidden side goes, on x0, x1, z0, z1."""
    shown, hidden = (y0, y1) if front < 0 else (y1, y0)
    lp = lambda d, rr: loop((x0 + d, x1 - d), z0 + d, z1 - d, rr, 2, nx, 1)
    rings = []
    hid = loop((x0 - inset[0], x1 + inset[1]), z0 - inset[2], z1 + inset[3], r, 2, nx, 1)
    rings.append([(x, hidden, z) for x, z in hid])
    for i in range(seg + 1):
        t = math.pi / 2 * i / seg
        d = r * (1 - math.cos(t))
        rings.append([(x, shown - front * r * (1 - math.sin(t)), z) for x, z in lp(d, max(r - d, 0.05))])
    return orient(loft("e", rings, [mat] * (len(rings) - 1), None, mat))


def flat_block(x0, x1, y0, y1, z0, z1, mat, r=1.0):
    """Standing on the table: only its bottom is rounded, its top is open."""
    n = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
    i = [(x0 + r, y0 + r), (x1 - r, y0 + r), (x1 - r, y1 - r), (x0 + r, y1 - r)]
    return orient(loft("e", [[(x, y, z1) for x, y in n], [(x, y, z0 + r) for x, y in n], [(x, y, z0) for x, y in i]], [mat] * 2, None, mat))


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


def solid_cylinder(x, z, y0, y1, r, mat, seg=20):
    rings = [[(x + r * math.cos(2 * math.pi * i / seg), y, z + r * math.sin(2 * math.pi * i / seg)) for i in range(seg)] for y in (y0, y1)]
    return loft("c", rings, [mat], mat, mat)


def solid_box(x0, x1, y0, y1, z0, z1, mat, top=None):
    """top is the half width and z1 at y0, if it narrows inwards."""
    a = (x0, x1, z1) if top is None else (-top[0], top[0], top[1])
    r0 = [(a[0], y0, z0), (a[1], y0, z0), (a[1], y0, a[2]), (a[0], y0, a[2])]
    r1 = [(x0, y1, z0), (x1, y1, z0), (x1, y1, z1), (x0, y1, z1)]
    return loft("c", [r0, r1], [mat], mat, mat)


# ---------------------------------------------------------------- case

def xy_loop(hw, y0, y1, r, seg=4, n=4):
    return loop(hw, y0, y1, r, seg, n, n)


def shell():
    """One loft, from the middle of the rear face around to the picture."""
    rings, mats = [], []

    def add(pts, mat):
        rings.append(pts)
        mats.append(mat)

    def section(y, d=0.0, r=10.0):
        return [(x, y, z) for x, z in loop(L.half_width(y) - d, L.bottom(y) + d, L.top(y) - d, max(r - d * .5, 1.0))]

    def back(y, d=0.0, at=None):
        q = y if at is None else at
        c = L.BOTTOM_CHAMFER - d * .6
        tc = tuple(max(v - d * .6, 1.0) for v in L.top_chamfer(q))
        return [(x, y, z) for x, z in hexloop(L.half_width(q) - d, L.bottom(q) + d, L.top(q) - d, tc, (c, c))]

    D = L.DEPTH
    for d, dy in ((5.0, 0.0), (1.5, 1.2), (0.0, 4.5)):
        add(back(D - dy, d, D), "case")
    for y in (340, 295, 250, 205, L.SLOPE[1], L.COLLAR[1], L.BAND_D + 1.5):
        add(back(y), "case")
    add(back(L.BAND_D, at=L.BAND_D + .01), "case")
    def mid(y, d=0.0):
        c = L.BOTTOM_CHAMFER - d * .6
        return [(x, y, z) for x, z in loop(L.HW - d, L.CAB[0] + d, L.CAB[1] - d, 10.0 - d * .5, bottom=c)]

    add(mid(L.BAND_D, 4.0), "case")
    add(mid(L.BAND_D - 2.0, 2.0), "case")
    add(mid(L.MID_D + .01), "case")
    for y in (L.MID_D, L.FRONT_D, 12):
        add(section(y), "case")
    add(section(6.0, .6, 9.7), "case")
    add(section(3.0, 1.9, 9.2), "case")
    add(section(1.0, 4.2, 8.4), "case")
    add(section(0, 7.5, 7.0), "case")

    def ring(dims, y, r, mat):
        add([(x, y, z) for x, z in loop(*dims, r)], mat)

    grow = lambda d, k: (d[0] + k, d[1] - k, d[2] + k)
    ring(grow(L.FRAME, .7), 0, L.FRAME_R + .5, "groove")
    ring(L.FRAME, L.FRAME_Y, L.FRAME_R, "frame")
    ring(grow(L.FRAME, -L.FRAME_LIP + 1.5), L.FRAME_Y, 4.0, "frame")
    ring(grow(L.FRAME, -L.FRAME_LIP), L.FRAME_Y + .6, 4.0, "frame")
    ring(grow(L.OPENING, .7), L.OPEN_Y, L.OPEN_R + .7, "frame")
    ring(L.OPENING, L.OPEN_Y + .8, L.OPEN_R, "rim")

    # The funnel ends on the tube, whose face comes forward between the corners
    (hx, hz) = L.SCREEN

    def fwd(x, z):
        u, v = min(abs(x) / hx, 1), min(abs(z - L.SCREEN_Z) / hz, 1)
        return 2.4 * (1 - u * u) + 1.4 * (1 - v * v)

    start = rings[-1]
    end = [(x, L.SCREEN_Y, z) for x, z in loop(hx - .3, L.SCREEN_Z - hz + .3, L.SCREEN_Z + hz - .3, L.SCREEN_R)]
    for t in (1 / 3, 2 / 3, 1.0):
        pts = []
        for a, b in zip(start, end):
            k = t * (1 - fwd(b[0], b[2]) / (L.SCREEN_Y - L.OPEN_Y - .8))
            pts.append(tuple(p + (q - p) * k for p, q in zip(a, b)))
        add(pts, "rim")
    add([(x, L.SCREEN_Y, z) for x, z in loop(hx - .8, L.SCREEN_Z - hz + .8, L.SCREEN_Z + hz - .8, L.SCREEN_R)], "rim")
    return loft("case", rings, mats[:-1], "case", "dark")


def plate(rings, mat):
    """Bands between outlines in x and y at heights: (z, inset, radius)."""
    hw, y0, y1, _, _ = L.BASE
    rs = [[(x, y, z) for x, y in xy_loop(hw - d, y0 + d, y1 - d, r)] for z, d, r in rings]
    return orient(loft("e", rs, [mat] * (len(rs) - 1), mat, mat))


def body():
    ob = shell()
    D = L.DEPTH
    cutters = []
    x, z, w, h = L.GROMMET
    cutters.append(solid_box(x - w / 2, x + w / 2, D - 5.0, D + 5, z - h / 2, z + h / 2, "panel"))
    x0, x1, z0, z1 = L.RECESS
    cutters.append(solid_box(-x1, -x0, D - 6.0, D + 5, z0, z1, "panel"))
    x, z, w, h = L.INLET
    cutters.append(solid_box(x - w / 2, x + w / 2, D - 15.0, D + 5, z - h / 2, z + h / 2, "black"))
    x, z = L.SWITCH
    cutters.append(solid_box(x - 7.5, x + 7.5, D - 4.0, D + 5, z - 4.0, z + 4.0, "black"))
    cut(ob, join(cutters, "cut"))

    bm = bmesh.new()
    bm.from_mesh(ob.data)
    bmesh.ops.delete(bm, geom=[f for f in bm.faces if f.material_index == M["dark"] and abs(f.calc_center_median().y - L.SCREEN_Y) < .1], context="FACES")
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=0.02)
    bmesh.ops.dissolve_degenerate(bm, dist=0.02, edges=bm.edges)
    # Light is per vertex in the app: no triangle may span the whole back
    for axis, steps in ((0, (-110, -55, 0, 55, 110)), (2, (110, 170, 230))):
        for s in steps:
            no = [0, 0, 0]
            no[axis] = 1
            co = [0, 0, 0]
            co[axis] = s
            geom = [f for f in bm.faces if f.calc_center_median().y > D - 1 and f.material_index == M["case"]]
            geom += list({e for f in geom for e in f.edges} | {v for f in geom for v in f.verts})
            bmesh.ops.bisect_plane(bm, geom=geom, dist=0.01, plane_co=co, plane_no=no)
    # The strip under the groove
    geom = [f for f in bm.faces if all(v.co.y < 13 for v in f.verts) and f.calc_center_median().z < L.FRAME[1]]
    geom += list({e for f in geom for e in f.edges} | {v for f in geom for v in f.verts})
    bmesh.ops.bisect_plane(bm, geom=geom, dist=0.01, plane_co=(0, 0, L.LIP_Z), plane_no=(0, 0, 1))
    bmesh.ops.triangulate(bm, faces=bm.faces, ngon_method="EAR_CLIP")
    bmesh.ops.dissolve_degenerate(bm, dist=0.01, edges=bm.edges)
    bmesh.ops.triangulate(bm, faces=bm.faces)
    bm.to_mesh(ob.data)
    bm.free()

    ex = []
    x0, x1, z0, z1 = L.BUTTON
    ex.append(block(x0, x1, -1.0, 9, z0, z1, "case", .8, nx=2))
    x, z, w, h = L.LED
    ex.append(block(x - w / 2, x + w / 2, -.4, 3, z - h / 2, z + h / 2, "led", .25, seg=1))

    # Stickers, apart from what they are on for a finer texture
    for i, (x0, x1, z0, z1) in enumerate(L.LABELS):
        y = D + .25 - (6.0 if i else 0)
        ex.append(new_obj("e", [(-x0, y, z0), (-x1, y, z0), (-x1, y, z1), (-x0, y, z1)], [(0, 1, 2, 3)], "label", False))

    x, z = L.SWITCH
    ex.append(block(x - 4.5, x - .5, D - 4.0, D + 2.0, z - 2.6, z + 2.6, "metal", .5, front=1, seg=1))
    x, z = L.CABLE
    ex.append(cylinder(x, z, D - 5.0, D - 2.0, 9.0, "black", 16))
    ex.append(cylinder(x, z, D - 5.0, D + 6.0, 6.2, "black", 16, 5.2, cap="dark", bevel=.8))

    # The stand
    _, _, _, h, r = L.BASE
    ex.append(plate([(0, 3.0, r - 2), (2.0, 0, r), (h - 4.0, 0, r), (h - 1.0, 2.0, r - 1.5), (h, 6.0, r - 4), (h + 2.5, 40.0, r)], "foot"))
    ty, tr = L.TURRET
    seg = 28
    rings = [[(tr1 * math.cos(2 * math.pi * i / seg), ty + tr1 * math.sin(2 * math.pi * i / seg), z) for i in range(seg)]
             for z, tr1 in ((h + 1.0, tr + 3.0), (h + 4.5, tr), (L.CAB[0] + 1.0, tr))]
    ex.append(loft("e", rings, ["foot"] * 2))

    ob = join([ob] + ex, "Monitor")
    me = ob.data
    t = math.tan(math.radians(L.LIP_LEAN))
    for v in me.vertices:
        if v.co.y < 13 and v.co.z < L.LIP_Z - .01 and v.co.z > L.CAB[0] - 1:
            v.co.y += (L.LIP_Z - v.co.z) * t
    bm = bmesh.new()
    bm.from_mesh(me)
    bmesh.ops.triangulate(bm, faces=bm.faces)
    bm.to_mesh(me)
    bm.free()
    me.polygons.foreach_set("use_smooth", [True] * len(me.polygons))
    me.set_sharp_from_angle(angle=math.radians(38))
    return ob


# ---------------------------------------------------------------- uv

def density(m, p, n):
    """How closely a triangle is looked at."""
    y, z = p.y * 1000, p.z * 1000
    if m == "label":
        return 2.0
    if m in ("frame", "led"):
        return 1.3
    if m in ("rim", "groove"):
        return .8
    if m in ("panel", "black", "metal"):
        return 1.2
    if m == "dark" or n.z < -.7:
        return .35
    if m == "foot":
        return .6
    if n.y < -.6 and y < 14:
        return 1.9
    if n.x > .8 and y < L.BAND_D + 1:
        return 1.5
    if n.y > .8 and y > L.DEPTH - 6:
        return 1.5
    return .9



def unwrap(ob):
    bpy.ops.object.select_all(action="DESELECT")
    ob.select_set(True)
    ob.data.uv_layers.new(name="UVMap")
    bpy.context.view_layer.objects.active = ob
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.smart_project(angle_limit=math.radians(50), island_margin=0.0, scale_to_bounds=False)
    bpy.ops.uv.select_all(action="SELECT")
    bpy.ops.uv.average_islands_scale()
    bpy.ops.object.mode_set(mode="OBJECT")
    scale_islands(ob)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.select_all(action="SELECT")
    bpy.ops.uv.pack_islands(rotate=True, rotate_method="AXIS_ALIGNED", scale=True, margin_method="FRACTION", margin=0.0014, shape_method="CONCAVE")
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

def dump(o):
    """Triangles in UV space, with positions in mm, for make_textures.py."""
    me = o.data
    me.calc_loop_triangles()
    co = np.zeros(len(me.vertices) * 3)
    me.vertices.foreach_get("co", co)
    co = co.reshape(-1, 3) * 1000
    uv = np.zeros(len(me.loops) * 2)
    me.uv_layers[0].data.foreach_get("uv", uv)
    uv = uv.reshape(-1, 2)
    ts = me.loop_triangles
    np.savez(os.path.join(WORK, "tris.npz"), mats=MATS, uv=np.array([uv[list(t.loops)] for t in ts]), pos=np.array([co[list(t.vertices)] for t in ts]),
             nrm=np.array([t.normal[:] for t in ts]), mat=np.array([t.material_index for t in ts]))
    return len(ts)


def bake_ao(o):
    sc = bpy.context.scene
    d = o.copy()
    d.data = o.data.copy()
    sc.collection.objects.link(d)
    o.hide_render = True
    # The picture closes the hole, the table is below
    hx, hz = L.SCREEN
    y, z = L.SCREEN_Y / 1000, L.SCREEN_Z / 1000
    s = new_obj("s", [(a * hx / 1000, y, z + b * hz / 1000) for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1))], [(0, 1, 2, 3)], "dark", False)
    t = new_obj("t", [(-2, -2, 0), (2, -2, 0), (2, 2, 0), (-2, 2, 0)], [(0, 1, 2, 3)], "dark", False)
    img = bpy.data.images.new("ao", 2048, 2048, float_buffer=True)
    mat = bpy.data.materials.new("ao")
    mat.use_nodes = True
    nd = mat.node_tree.nodes.new("ShaderNodeTexImage")
    nd.image = img
    mat.node_tree.nodes.active = nd
    d.data.materials.clear()
    d.data.materials.append(mat)
    d.data.polygons.foreach_set("material_index", [0] * len(d.data.polygons))
    sc.render.engine = "CYCLES"
    sc.cycles.samples = 96
    sc.world = sc.world or bpy.data.worlds.new("w")
    sc.world.light_settings.distance = 0.05
    bpy.ops.object.select_all(action="DESELECT")
    d.select_set(True)
    bpy.context.view_layer.objects.active = d
    bpy.ops.object.bake(type="AO", margin=6)
    a = np.zeros(2048 * 2048 * 4, np.float32)
    img.pixels.foreach_get(a)
    np.save(os.path.join(WORK, "ao.npy"), a.reshape(2048, 2048, 4)[..., 0])
    for x in (d, s, t):
        bpy.data.objects.remove(x)
    o.hide_render = False


def geo():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.scene.unit_settings.system = "METRIC"
    b = body()
    b.data.transform(Matrix.Scale(0.001, 4))
    unwrap(b)
    bpy.context.view_layer.objects.active = b
    m = b.modifiers.new("wn", "WEIGHTED_NORMAL")
    m.keep_sharp, m.weight = True, 80
    bpy.ops.object.modifier_apply(modifier="wn")
    print("TRIS", dump(b))
    bake_ao(b)
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(WORK, "geo.blend"))


def material(name, glow=None):
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    nt = mat.node_tree
    bsdf = nt.nodes["Principled BSDF"]

    def tex(file, cs):
        nd = nt.nodes.new("ShaderNodeTexImage")
        nd.image = bpy.data.images.load(os.path.join(HERE, "textures", file), check_existing=True)
        nd.image.colorspace_settings.name = cs
        return nd

    nt.links.new(tex("1950_basecolor.png", "sRGB").outputs[0], bsdf.inputs["Base Color"])
    orm = tex("1950_orm.png", "Non-Color")
    sep = nt.nodes.new("ShaderNodeSeparateColor")
    nt.links.new(orm.outputs[0], sep.inputs[0])
    nt.links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
    nt.links.new(sep.outputs["Blue"], bsdf.inputs["Metallic"])
    nm = nt.nodes.new("ShaderNodeNormalMap")
    nt.links.new(tex("1950_normal.png", "Non-Color").outputs[0], nm.inputs["Color"])
    nt.links.new(nm.outputs[0], bsdf.inputs["Normal"])
    grp = bpy.data.node_groups.get("glTF Material Output")
    if not grp:
        grp = bpy.data.node_groups.new("glTF Material Output", "ShaderNodeTree")
        grp.interface.new_socket("Occlusion", in_out="INPUT", socket_type="NodeSocketFloat")
    g = nt.nodes.new("ShaderNodeGroup")
    g.node_tree = grp
    nt.links.new(sep.outputs["Red"], g.inputs["Occlusion"])
    if glow:
        bsdf.inputs["Emission Color"].default_value = (*glow, 1)
        bsdf.inputs["Emission Strength"].default_value = 1.0
    return mat


def plain(name, color, rough, alpha=1.0):
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    b = mat.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = (*color, 1)
    b.inputs["Roughness"].default_value = rough
    b.inputs["Alpha"].default_value = alpha
    if alpha < 1:
        mat.surface_render_method = "BLENDED"
    return mat


def final():
    bpy.ops.wm.open_mainfile(filepath=os.path.join(WORK, "geo.blend"))
    b = bpy.data.objects["Monitor"]
    led = [int(p.material_index == M["led"]) for p in b.data.polygons]
    b.data.materials.clear()
    b.data.materials.append(material("1950"))
    b.data.materials.append(material("1950_Led", (.1, .9, .15)))
    b.data.polygons.foreach_set("material_index", led)
    # The app wants the middle of the picture at the origin
    b.data.transform(Matrix.Translation((0, -L.SCREEN_Y / 1000, -L.SCREEN_Z / 1000)))
    (hx, hz), dy, m = L.SCREEN, L.GLASS_DEPTH, L.GLASS_MARGIN
    root = bpy.data.objects.new("Commodore_1950", None)
    root.empty_display_size = .05
    bpy.context.collection.objects.link(root)
    b.parent = root
    for name, y, k, mat in (("Screen", 0, 0, plain("Screen", (.012, .014, .014), .35)), ("Glass", -dy, m, plain("Glass", (.8, .8, .8), .04, .06))):
        o = new_obj(name, [(a * (hx + k) / 1000, y / 1000, c * (hz + k) / 1000) for a, c in ((-1, -1), (1, -1), (1, 1), (-1, 1))], [(0, 1, 2, 3)], "dark", False)
        o.data.uv_layers.new(name="UVMap")
        for i, uv in enumerate(((0, 0), (1, 0), (1, 1), (0, 1))):
            o.data.uv_layers[0].data[i].uv = uv
        o.data.materials.clear()
        o.data.materials.append(mat)
        o.parent = root
    bpy.ops.outliner.orphans_purge(do_recursive=True)
    bpy.ops.export_scene.gltf(filepath=os.path.join(HERE, "1950.glb"), export_format="GLB", export_tangents=True,
                              export_animations=False, export_yup=True, export_image_format="AUTO", export_cameras=False, export_lights=False)
    path = os.path.join(HERE, "1950.blend")
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=path)
    bpy.ops.file.make_paths_relative()
    bpy.ops.wm.save_as_mainfile(filepath=path)


{"geo": geo, "final": final}[STAGE]()
