"""Build the 1702. Run through build.sh:
  blender -b --python-exit-code 1 -P build_1702.py -- geo|final <workdir>"""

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
MATS = "case frame rim strip back plate silver window black metal red yellow white button led foot dark label grille recess".split()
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


def loop(hw, z0, z1, r, seg=4, nx=8, nz=6, bulge=None):
    """A rounded rectangle in x and z, counter-clockwise seen from the front,
    with its long sides divided: always the same number of points."""
    x0, x1 = (-hw, hw) if not isinstance(hw, tuple) else hw
    pts = []
    for cx, cz, a in ((x1 - r, z1 - r, 0), (x0 + r, z1 - r, 90), (x0 + r, z0 + r, 180), (x1 - r, z0 + r, 270)):
        pts.append([(cx + r * math.cos(math.radians(a + 90 * i / seg)), cz + r * math.sin(math.radians(a + 90 * i / seg))) for i in range(seg + 1)])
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


def zcyl(x, y, r, z1, mat, seg=16):
    """Standing on the table, open at z1."""
    rings = [[(x + q * math.cos(2 * math.pi * i / seg), y + q * math.sin(2 * math.pi * i / seg), z) for i in range(seg)] for z, q in ((z1, r), (1.0, r), (0.0, r - 1.0))]
    return orient(loft("e", rings, [mat] * 2, None, mat))


def top_part(hw, ys, zs, z0, mat):
    """A strip of the top with walls down to z0, open below: its height changes along y."""
    xs = [-hw + 2 * hw * i / 8 for i in range(9)]
    n = len(ys)
    vs = [(x, y, z) for y, z in zip(ys, zs) for x in xs]
    fs = [(j * 9 + i, j * 9 + i + 1, (j + 1) * 9 + i + 1, (j + 1) * 9 + i) for j in range(n - 1) for i in range(8)]
    edge = [j * 9 for j in range(n)] + [(n - 1) * 9 + i for i in range(1, 9)] + [j * 9 + 8 for j in range(n - 2, -1, -1)] + list(range(7, 0, -1))
    k = len(vs)
    vs += [(vs[e][0], vs[e][1], z0) for e in edge]
    m = len(edge)
    fs += [(edge[i], edge[(i + 1) % m], k + (i + 1) % m, k + i) for i in range(m)]
    ob = new_obj("e", vs, fs, mat)
    bm = bmesh.new()
    bm.from_mesh(ob.data)
    if sum(f.normal.z for f in bm.faces) < 0:
        bmesh.ops.reverse_faces(bm, faces=bm.faces)
    bm.to_mesh(ob.data)
    bm.free()
    return ob


# ---------------------------------------------------------------- case

def shell():
    """One loft, from the back wall around to the picture."""
    rings, mats = [], []

    def ring(dims, y, r, mat):
        rings.append([(x, y, z) for x, z in loop(*dims, r)])
        mats.append(mat)

    grow = lambda d, k: (d[0] + k, d[1] - k, d[2] + k)
    y, hw, z0, z1, r = L.COVER[-1]
    ring((hw - 5, z0 + 5, z1 - 5), y, r, "back")
    for y, hw, z0, z1, r in reversed(L.COVER[1:]):
        ring((hw, z0, z1), y, r, "back")
    y, hw, z0, z1, r = L.COVER[0]
    ring((hw, z0, z1), y, r, "case")
    box = (L.SLEEVE_HW, L.BASE, L.TOP)
    for y in (L.SLEEVE_Y, 150, 105, 60, L.SEAM_Y):
        ring(box, y, 5.0, "case")
    box = (L.HW, L.BASE, L.TOP)
    for y in (L.SEAM_Y, 1.5):
        ring(box, y, 5.0, "case")
    ring(grow(box, -1.5), 0, 4.0, "case")
    ring(grow(L.SURROUND, .8), 0, 3.5, "frame")
    ring(L.SURROUND, L.STEP_Y, 3.0, "frame")
    for i, (hw, z0, z1, y, r) in enumerate(L.STEPS):
        ring((hw, z0, z1), y, r, "frame" if i < len(L.STEPS) - 1 else "rim")
    (hx, hz), r = L.SCREEN, L.SCREEN_R
    ring((hx + 2.5, L.SCREEN_Z - hz - 1.5, L.SCREEN_Z + hz + 1.5), L.SCREEN_Y - .5, r + 1, "rim")
    ring((hx - .8, L.SCREEN_Z - hz + .8, L.SCREEN_Z + hz - .8), L.SCREEN_Y, r - .8, "rim")
    return loft("case", rings, mats, "back", "dark")


def notch():
    n, (ay, az), (ly, lz), d = L.NOTCH_Z, L.APEX, L.LIP, L.DOOR_Y
    prof = [(-6, n + 6 * (n - az) / ay), (ay, az), (ly, lz), (ly, L.CHIN_Z + .6), (ly + .6, L.CHIN_Z), (d, L.CHIN_Z), (d, L.CHIN_Z0), (d + 6, L.CHIN_Z0), (d + 6, -6), (-6, -6)]
    return loft("c", [[(x, y, z) for y, z in prof] for x in (-200, 200)], ["strip"], "strip", "strip")


def lean(ob):
    """Built upright at y = 0, laid on the logo strip: heights stay, as the painting goes by x and z."""
    for v in ob.data.vertices:
        v.co.y += L.strip_y(v.co.z)
    return ob


def body():
    ob = shell()
    cutters = [notch()]
    y0, y1, z0, z1, d = L.HANDLE
    for s in (1, -1):
        a, b = sorted((s * (L.SLEEVE_HW - d), s * (L.SLEEVE_HW + 8)))
        cutters.append(solid_box(a, b, y0, y1, z0, z1, "recess"))
    cut(ob, join(cutters, "cut"))

    bm = bmesh.new()
    bm.from_mesh(ob.data)
    bmesh.ops.delete(bm, geom=[f for f in bm.faces if f.material_index == M["dark"] and abs(f.calc_center_median().y - L.SCREEN_Y) < .1], context="FACES")
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=0.02)
    bmesh.ops.dissolve_degenerate(bm, dist=0.02, edges=bm.edges)
    for axis, steps in ((0, (-120, -60, 0, 60, 120)), (2, (120, 180, 240))):
        for s in steps:
            no, co = [0, 0, 0], [0, 0, 0]
            no[axis], co[axis] = 1, s
            geom = [f for f in bm.faces if f.calc_center_median().y > L.WALL_Y - .5 or (f.material_index == M["strip"] and axis == 0)]
            geom += list({e for f in geom for e in f.edges} | {v for f in geom for v in f.verts})
            bmesh.ops.bisect_plane(bm, geom=geom, dist=0.01, plane_co=co, plane_no=no)
    bmesh.ops.triangulate(bm, faces=bm.faces, ngon_method="EAR_CLIP")
    bmesh.ops.dissolve_degenerate(bm, dist=0.01, edges=bm.edges)
    bmesh.ops.triangulate(bm, faces=bm.faces)
    bm.to_mesh(ob.data)
    bm.free()

    ex = []
    c, w = L.JACK_Y, L.WALL_Y
    p = L.LOGO_Y
    x0, x1, z0, z1 = L.LOGO
    ex.append(block(x0 - .8, x1 + .8, p + .4, L.APEX[0] + 2, z0 - .6, z1 + .4, "strip", .5, nx=3))
    ex.append(block(x0, x1, p, p + 2, z0, z1, "silver", .4, nx=3))
    x0, x1, z0, z1 = L.WINDOW
    ex.append(block(x0, x1, p - .3, p + 2, z0 + .2, z1 - .2, "window", .25, seg=1))
    x, z, lw, lh = L.LED
    ex.append(block(x - lw / 2, x + lw / 2, p - .9, p + .8, z - lh / 2, z + lh / 2, "led", .3, seg=1))
    x0, x1, z0, z1 = L.PLINTH
    ex.append(lean(block(x0, x1, -1.7, 2, z0, z1, "strip", .8, nx=2)))
    x0, x1, z0, z1 = L.MODEL
    ex.append(lean(block(x0, x1, -2.1, -.9, z0, z1, "silver", .3, seg=1, nx=2)))
    x0, x1, z0, z1 = L.BUTTON
    ex.append(block(x0, x1, 1.0, L.APEX[0] + 2, z0, z1, "button", 1.0))
    x0, x1, z0, z1 = L.JACKS
    ex.append(block(x0, x1, c, L.DOOR_Y + 2, z0, z1, "strip", .8, nx=2))
    for x, z, col, _ in L.FRONT_RCA:
        ex.append(cylinder(x, z, c + 1, c - 1.2, 4.4, "metal", 16, cap="metal"))
        ex.append(cylinder(x, z, c - 1.0, c - 1.6, 3.4, col, 14))

    # The neck of the tube
    bw, z0, z1, fw, f0, f1, fy = L.NECK
    rings = [[(x, y, z) for x, z in loop(*d, r, 3, 5, 5)] for y, d, r in (
        (w - 3, (bw + 2.5, z0 - 2.5, z1 + 2.5), 14), (w + 3, (bw, z0, z1), 13), (fy - 9, (fw + 1.5, f0 - 1.5, f1 + 1.5), 13),
        (fy - 3.0, (fw, f0, f1), 12), (fy - .8, (fw - 1.2, f0 + 1.2, f1 - 1.2), 11), (fy, (fw - 4, f0 + 4, f1 - 4), 9))]
    inner = [[(x, fy, z) for x, z in loop(fw - 30, f0 + 30, f1 - 30, 2, 3, 5, 5)]]
    ex.append(orient(loft("e", rings + inner, ["back"] * len(rings), None, "back")))
    for (x0, x1, z0, z1), y in ((L.RATING, fy + .25), (L.FCC, w + .25)):
        ex.append(new_obj("e", [(-x0, y, z0), (-x1, y, z0), (-x1, y, z1), (-x0, y, z1)], [(0, 1, 2, 3)], "label", False))
    x0, x1, z0, z1 = L.PLATE
    ex.append(block(-x1, -x0, w - 2, w + 1.5, z0, z1, "plate", .8, front=1, nx=2))
    for x, z, col in L.REAR_RCA:
        ex.append(cylinder(x, z, w, w + 7.5, 4.3, "metal", 16, cap="metal"))
        ex.append(cylinder(x, z, w + 7.3, w + 8.0, 3.3, col, 14))
    x, z = L.SWITCH
    ex.append(block(x - 2.2, x + 2.2, w, w + 6, z - 2, z + 2, "black", .5, front=1, seg=1))
    x, z = L.GROMMET
    t = L.TIERS[0]
    ex.append(block(x - 12, x + 12, t - 26, t + 1.5, z - 26, z + 14, "back", 2.0, front=1))
    ex.append(cylinder(x, z - 10, t + 1, t + 11, 5.5, "black", 12, 4.5))

    hw, y0, y1, on, rise = L.GRILLE
    ys = [y0 + (y1 - y0) * i / 4 for i in range(5)] + [y1 + on]
    ex.append(top_part(hw, ys, [L.TOP + .2 + (rise - .2) * min(i, 4) / 4 for i in range(6)], L.TOP - 3, "grille"))
    hw, y0, y1, z0, z1 = L.BLOCK
    ex.append(top_part(hw, [y0, (y0 + y1) / 2, y1], [z1] * 3, z0, "back"))
    for x, y, r, z1 in L.FEET:
        for s in (1, -1):
            ex.append(zcyl(s * x, y, r, z1, "foot"))

    ob = join([ob] + ex, "Monitor")
    me = ob.data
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
    y = p.y * 1000
    if m in ("silver", "window", "led"):
        return 2.6
    if m in ("label", "plate"):
        return 4.0
    if m == "strip":
        return 2.0 if n.y < -.3 else .9
    if m in ("frame", "button", "metal", "red", "yellow", "white", "black"):
        return 1.3
    if m in ("rim", "grille"):
        return 1.0
    if m in ("dark", "foot") or n.z < -.7:
        return .3
    if m == "recess":
        return .8
    if m == "back":
        return 1.2 if y > 379 else .75
    return 1.5 if n.y < -.8 else .85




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

    nt.links.new(tex("1702_basecolor.png", "sRGB").outputs[0], bsdf.inputs["Base Color"])
    orm = tex("1702_orm.png", "Non-Color")
    sep = nt.nodes.new("ShaderNodeSeparateColor")
    nt.links.new(orm.outputs[0], sep.inputs[0])
    nt.links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
    nt.links.new(sep.outputs["Blue"], bsdf.inputs["Metallic"])
    nm = nt.nodes.new("ShaderNodeNormalMap")
    nt.links.new(tex("1702_normal.png", "Non-Color").outputs[0], nm.inputs["Color"])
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
    b.data.materials.append(material("1702"))
    b.data.materials.append(material("1702_Led", (.9, .03, .02)))
    b.data.polygons.foreach_set("material_index", led)
    # The app wants the middle of the picture at the origin
    b.data.transform(Matrix.Translation((0, -L.SCREEN_Y / 1000, -L.SCREEN_Z / 1000)))
    (hx, hz), dy, m = L.SCREEN, L.GLASS_DEPTH, L.GLASS_MARGIN
    root = bpy.data.objects.new("Commodore_1702", None)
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
    bpy.ops.export_scene.gltf(filepath=os.path.join(HERE, "1702.glb"), export_format="GLB", export_tangents=True,
                              export_animations=False, export_yup=True, export_image_format="AUTO", export_cameras=False, export_lights=False)
    path = os.path.join(HERE, "1702.blend")
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=path)
    bpy.ops.file.make_paths_relative()
    bpy.ops.wm.save_as_mainfile(filepath=path)


{"geo": geo, "final": final}[STAGE]()
