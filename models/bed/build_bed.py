"""Build the bed. Stages, each run as
  blender -b -t 5 --python-exit-code 1 -P build_bed.py -- <stage> <workdir>
sim: cloth at full resolution. geo: frame, low meshes, UVs, baked maps.
final: material, bed.glb and bed.blend."""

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
T = L.TEX


def link(o):
    bpy.context.scene.collection.objects.link(o)
    return o


def new_obj(name, verts, faces):
    me = bpy.data.meshes.new(name)
    me.from_pydata(verts, [], faces)
    me.update()
    return link(bpy.data.objects.new(name, me))


def activate(o):
    bpy.ops.object.select_all(action="DESELECT")
    o.select_set(True)
    bpy.context.view_layer.objects.active = o


def box(name, x0, x1, y0, y1, z0, z1, bevel=0.0, seg=1):
    v = [(x, y, z) for z in (z0, z1) for y in (y0, y1) for x in (x0, x1)]
    f = [(0, 2, 3, 1), (4, 5, 7, 6), (0, 1, 5, 4), (2, 6, 7, 3), (0, 4, 6, 2), (1, 3, 7, 5)]
    o = new_obj(name, v, f)
    if bevel:
        bm = bmesh.new()
        bm.from_mesh(o.data)
        bmesh.ops.bevel(bm, geom=bm.edges[:] + bm.verts[:], offset=bevel, segments=seg, profile=0.5, affect="EDGES")
        bm.to_mesh(o.data)
        bm.free()
    return o


def join(obs, name):
    activate(obs[0])
    for o in obs:
        o.select_set(True)
    bpy.ops.object.join()
    o = bpy.context.view_layer.objects.active
    o.name = o.data.name = name
    return o


def uv_rect(r, u, v):
    """Atlas pixel rect, y down, to UV; u and v in 0..1 of the rect."""
    return ((r[0] + u * (r[2] - r[0])) / T, 1 - (r[1] + v * (r[3] - r[1])) / T)


# ---------------------------------------------------------------- cloth

def cushion(name, x0, x1, y0, y1, z, gap, h, r_top, r_under, edge=0.03):
    """Two sheets joined along their border. UVs are the flat shape."""
    nx, ny = round((x1 - x0) / h), round((y1 - y0) / h)
    top = lambda i, j: j * (nx + 1) + i
    rim = lambda i, j: i in (0, nx) or j in (0, ny)
    half = lambda i, j: gap / 2 * math.sqrt(1 - (1 - min(1, min(i, nx - i, j, ny - j) * h / edge)) ** 2)
    verts, under = [], {}
    for j in range(ny + 1):
        for i in range(nx + 1):
            verts.append((x0 + (x1 - x0) * i / nx, y0 + (y1 - y0) * j / ny, z + half(i, j)))
    for j in range(1, ny):
        for i in range(1, nx):
            under[i, j] = len(verts)
            verts.append((x0 + (x1 - x0) * i / nx, y0 + (y1 - y0) * j / ny, z - half(i, j)))
    bot = lambda i, j: top(i, j) if rim(i, j) else under[i, j]
    faces, uvs = [], []
    for j in range(ny):
        for i in range(nx):
            c = ((i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1))
            faces.append([top(*q) for q in c])
            uvs += [uv_rect(r_top, a / nx, b / ny) for a, b in c]
            c = c[::-1]
            faces.append([bot(*q) for q in c])
            uvs += [uv_rect(r_under, a / nx, b / ny) for a, b in c]
    o = new_obj(name, verts, faces)
    o.data.uv_layers.new(name="UVMap").data.foreach_set("uv", np.array(uvs).ravel())
    o.data.polygons.foreach_set("use_smooth", [True] * len(faces))
    return o


def collider(o, friction=15.0, outer=0.004):
    o.modifiers.new("col", "COLLISION")
    o.collision.thickness_outer = outer
    o.collision.thickness_inner = 0.02
    o.collision.cloth_friction = friction
    o.collision.damping = 0.9
    return o


def cloth(o, frames, pressure=0.0, mass=0.02, bend=0.5, tension=15.0, grow=0.0, pin=None):
    m = o.modifiers.new("cloth", "CLOTH")
    s, c = m.settings, m.collision_settings
    s.quality = 8
    s.mass = mass
    s.tension_stiffness = s.compression_stiffness = tension
    s.shear_stiffness = tension / 3
    s.bending_stiffness = bend
    s.tension_damping = s.compression_damping = s.shear_damping = 8
    s.bending_damping = 1.0
    s.air_damping = 2.0
    if pressure:
        s.use_pressure = True
        s.uniform_pressure_force = pressure
    s.shrink_min = -grow
    if pin:
        g = o.vertex_groups.new(name="pin")
        g.add(pin, 1.0, "REPLACE")
        s.vertex_group_mass = "pin"
    c.use_collision = True
    c.collision_quality = 4
    c.distance_min = 0.004
    c.use_self_collision = False
    m.point_cache.frame_start, m.point_cache.frame_end = 1, frames
    sc = bpy.context.scene
    sc.frame_end = frames
    for f in range(1, frames + 1):
        sc.frame_set(f)
    dg = bpy.context.evaluated_depsgraph_get()
    me = bpy.data.meshes.new_from_object(o.evaluated_get(dg))
    o.modifiers.remove(m)
    old = o.data
    o.data = me
    bpy.data.meshes.remove(old)
    sc.frame_set(1)
    return o


def extent(o):
    co = np.array([o.matrix_world @ v.co for v in o.data.vertices])
    return np.round(co.min(0), 3), np.round(co.max(0), 3)


def sheet(name, x0, x1, y0, y1, z, h):
    nx, ny = round((x1 - x0) / h), round((y1 - y0) / h)
    verts = [(x0 + (x1 - x0) * i / nx, y0 + (y1 - y0) * j / ny, z) for j in range(ny + 1) for i in range(nx + 1)]
    faces = [(j * (nx + 1) + i, j * (nx + 1) + i + 1, (j + 1) * (nx + 1) + i + 1, (j + 1) * (nx + 1) + i) for j in range(ny) for i in range(nx)]
    return new_obj(name, verts, faces), nx, ny


def blur(a, n):
    for _ in range(n):
        p = np.pad(a, ((1, 1), (1, 1)) + ((0, 0),) * (a.ndim - 2), mode="edge")
        a = (p[:-2, 1:-1] + p[2:, 1:-1] + p[1:-1, :-2] + p[1:-1, 2:] + 4 * a) / 8
    return a


def noise(shape, cell, seed):
    """Smooth noise in -1..1 with features about cell grid steps wide."""
    r = np.random.default_rng(seed)
    g = r.uniform(-1, 1, (shape[0] // cell + 3, shape[1] // cell + 3))
    y, x = np.mgrid[0:shape[0], 0:shape[1]] / cell
    yi, xi = y.astype(int), x.astype(int)
    fy, fx = y - yi, x - xi
    fy, fx = fy * fy * (3 - 2 * fy), fx * fx * (3 - 2 * fx)
    return (g[yi, xi] * (1 - fy) * (1 - fx) + g[yi + 1, xi] * fy * (1 - fx) + g[yi, xi + 1] * (1 - fy) * fx + g[yi + 1, xi + 1] * fy * fx)


def grid_normals(P):
    n = np.cross(np.gradient(P, axis=1), np.gradient(P, axis=0))
    return n / np.linalg.norm(n, axis=-1, keepdims=True)


def fatten(P, h):
    """The duvet's upper side: the simulated sheet moved out by its filling."""
    ny, nx = P.shape[0] - 1, P.shape[1] - 1
    j, i = np.mgrid[0:ny + 1, 0:nx + 1]
    d = np.minimum(np.minimum(i, nx - i), np.minimum(j, ny - j)) * h
    prof = np.sqrt(1 - (1 - np.minimum(1, d / 0.035)) ** 2)
    t = L.DUVET_GAP * prof * (1 + 0.22 * noise(d.shape, 14, 1) + 0.10 * noise(d.shape, 5, 2))
    # stitched channels across and along
    for c, n in ((i * h, 0.275), (j * h, 0.36)):
        q = np.abs((c / n + 0.5) % 1 - 0.5) * n
        t *= 1 - 0.3 * np.exp(-(q / 0.022) ** 2)
    return P + grid_normals(blur(P, 6)) * t[..., None]


def hang_folds(P, h):
    """Soft vertical folds where the sheet hangs on the room side, deeper towards its edge."""
    m = L.MATTRESS
    ny, nx = P.shape[0] - 1, P.shape[1] - 1
    y = P[..., 1]
    wob = noise((ny + 1, nx + 1), 30, 5)[:, :1]
    wave = 0.5 + 0.5 * np.sin(2 * np.pi * (y / 0.31 + 0.45 * wob))
    k = np.clip((m[5] - 0.03 - P[..., 2]) / 0.10, 0, 1) * (P[..., 0] > m[1] - 0.01)
    k = k * k * (3 - 2 * k)
    P[..., 0] += 0.02 * k * wave ** 1.5
    P[..., 2] += 0.012 * k * (noise((ny + 1, nx + 1), 22, 6)[:, :1] - wave * 0.6)
    return P


def squeeze(co, axis, start, limit):
    """Bend what lies beyond start so that it stays inside limit."""
    k = co[:, axis] > start
    t, lim = co[k, axis] - start, limit - start
    co[k, axis] = start + t / (1 + (t / lim) ** 3) ** (1 / 3)


def set_co(o, co):
    o.data.vertices.foreach_set("co", np.asarray(co, np.float64).ravel())
    o.data.update()


def get_co(o):
    co = np.zeros(len(o.data.vertices) * 3)
    o.data.vertices.foreach_get("co", co)
    return co.reshape(-1, 3)


def dent(o, cx, cy, depth, sigma):
    """Press the middle of a pillow's upper side in."""
    (w, h), g = L.PILLOW, L.PILLOW_GRID
    nx, ny = round(w / g), round(h / g)
    co = get_co(o)
    n = (nx + 1) * (ny + 1)
    G = co[:n].reshape(ny + 1, nx + 1, 3)
    j, i = np.mgrid[0:ny + 1, 0:nx + 1]
    k = np.exp(-(((i / nx - cx) * w) ** 2 + ((j / ny - cy) * h) ** 2) / (2 * sigma ** 2))
    co[:n] = (G - grid_normals(blur(G, 3)) * (depth * k)[..., None]).reshape(-1, 3)
    set_co(o, co)


def place(o, loc, rx, rz):
    o.data.transform(Matrix.Translation(loc) @ Matrix.Rotation(math.radians(rz), 4, "Z") @ Matrix.Rotation(math.radians(rx), 4, "X"))


def sim():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    E = lambda k, d: float(os.environ.get(k, d))
    m, B, h = L.MATTRESS, L.BOX, L.DUVET_GRID
    cols = [
        box("c_mattress", *m, bevel=L.MATTRESS_EDGE, seg=4),
        box("c_rail", m[1] - L.BOARD, m[1], -1.0, 1.0, *L.RAIL_Z),
        box("c_foot", B[0], B[1], L.Y_FOOT + 0.005, B[3] + 0.1, 0.0, 1.2),
        box("c_wall", B[0] - 0.1, B[0], -1.3, 1.3, 0.0, 1.2),
        box("c_head", B[0] - 0.1, B[1] + 0.1, B[2] - 0.1, B[2] + L.POST, 0.0, 1.2),
        box("c_post", L.POST_X[1], L.POST_X[1] + L.POST, L.Y_FOOT, B[3], 0.0, L.FOOT_Z),
    ]
    for c in cols:
        collider(c, friction=80.0)
    d = L.DUVET
    sh, nx, ny = sheet("sheet", *d, m[5] + 0.006, h)
    pin = [v.index for v in sh.data.vertices if (v.co.x < d[0] + 0.03 and v.co.y < m[3] - 0.08) or (v.co.y < d[2] + 0.03 and v.co.x < m[1] - 0.08)]
    cloth(sh, int(E("DF", 100)), mass=0.012, bend=E("DB", 0.6), grow=E("DG", 0.04), pin=pin if E("PIN", 0) else None)
    P = get_co(sh).reshape(ny + 1, nx + 1, 3)
    bpy.data.objects.remove(sh)
    P = hang_folds(P, h)
    top = fatten(P, h)
    duvet = cushion("Duvet_hi", *d, 0, 0.01, h, L.UV_DUVET, L.UV_DUVET_UNDER)
    co = get_co(duvet)
    n = (nx + 1) * (ny + 1)
    co[:n] = top.reshape(-1, 3)
    inner = np.zeros((ny + 1, nx + 1), bool)
    inner[1:-1, 1:-1] = True
    co[n:] = P[inner]
    print("DUVET_RAW", co.min(0).round(3), co.max(0).round(3))
    squeeze(co, 0, m[1] + 0.02, B[1] - 0.002)
    set_co(duvet, co)
    print("DUVET", *extent(duvet))
    top = float(np.percentile(co[:n][(co[:n, 1] < -0.2) & (co[:n, 0] < 0.3), 2], 80))
    print("DUVET_TOP", top)
    cols.append(collider(box("c_bed", m[0], m[1], m[2], m[3], m[4], top - 0.004), friction=40.0))

    if E("NOP", 0):
        for c in cols:
            bpy.data.objects.remove(c)
        bpy.ops.wm.save_as_mainfile(filepath=os.path.join(WORK, "sim.blend"))
        return
    w, h = L.PILLOW
    PP, PF, PM = E("PP", 4.0), int(E("PF", 45)), E("PM", 0.012)
    p1 = cushion("Pillow_1_hi", -w / 2, w / 2, -h / 2, h / 2, 0, 0.02, L.PILLOW_GRID, L.UV_PILLOW[0], L.UV_PILLOW[2], edge=0.02)
    tilt = math.radians(E("TILT", 50))
    hh = h / 2 - 0.01
    cy, cz = L.Y_HEAD + L.POST + 0.06 + hh * math.cos(tilt), top + 0.035 + hh * math.sin(tilt)
    place(p1, (-0.04, cy, cz), -math.degrees(tilt), 2)
    stop = collider(box("c_stop", -0.5, 0.5, cy + hh * math.cos(tilt) + 0.03, cy + hh * math.cos(tilt) + 0.1, top - 0.05, top + 0.06), friction=40.0)
    cloth(p1, PF, pressure=PP, mass=PM, bend=0.3)
    print("PILLOW_1", *extent(p1))
    bpy.data.objects.remove(stop)
    collider(p1, friction=40.0, outer=0.003)

    p2 = cushion("Pillow_2_hi", -w / 2, w / 2, -h / 2, h / 2, 0, 0.02, L.PILLOW_GRID, L.UV_PILLOW[1], L.UV_PILLOW[3], edge=0.02)
    place(p2, (0.015, cy + hh * math.cos(tilt) + E("P2Y", 0.19), top + E("P2Z", 0.115)), E("P2T", 12), -6)
    cloth(p2, PF, pressure=PP, mass=PM, bend=0.3)
    print("PILLOW_2", *extent(p2))
    dent(p1, 0.45, 0.5, 0.012, 0.11)
    dent(p2, 0.55, 0.5, 0.022, 0.10)
    for c in cols:
        bpy.data.objects.remove(c)
    p1.modifiers.clear()
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(WORK, "sim.blend"))


# ---------------------------------------------------------------- low meshes

def grids(o, nx, ny):
    co = get_co(o)
    n = (nx + 1) * (ny + 1)
    top = co[:n].reshape(ny + 1, nx + 1, 3)
    under = top.copy()
    under[1:-1, 1:-1] = co[n:].reshape(ny - 1, nx - 1, 3)
    return top, under


def lines(G, axis, m, k):
    """m + 1 grid coordinates along axis, closer together where the sheet bends."""
    c = np.linalg.norm(np.diff(G, 2, axis=axis), axis=-1).mean(axis=1 - axis)
    c = np.pad(c, 1, mode="edge")
    for _ in range(3):
        c = np.convolve(np.pad(c, 1, mode="edge"), (0.25, 0.5, 0.25), mode="valid")
    dens = 1 + k * c / c.mean()
    acc = np.concatenate([[0], np.cumsum((dens[:-1] + dens[1:]) / 2)])
    return np.interp(np.linspace(0, 1, m + 1), acc / acc[-1], np.arange(len(acc)))


def sample(G, ys, xs):
    y0 = np.minimum(ys.astype(int), G.shape[0] - 2)
    x0 = np.minimum(xs.astype(int), G.shape[1] - 2)
    fy, fx = (ys - y0)[:, None, None], (xs - x0)[None, :, None]
    g = lambda a, b: G[y0 + a][:, x0 + b]
    return g(0, 0) * (1 - fy) * (1 - fx) + g(1, 0) * fy * (1 - fx) + g(0, 1) * (1 - fy) * fx + g(1, 1) * fy * fx


def low_cushion(name, hi, nx, ny, mx, my, r_top, r_under, rings=None, k=3.0):
    top, under = grids(hi, nx, ny)
    xs, ys = lines(top, 1, mx, k), lines(top, 0, my, k)
    A, U = sample(top, ys, xs), sample(under, ys, xs)
    verts = [tuple(p) for p in A.reshape(-1, 3)]
    tid = lambda i, j: j * (mx + 1) + i
    uid = {}

    def bot(i, j):
        if i in (0, mx) or j in (0, my):
            return tid(i, j)
        if (i, j) not in uid:
            uid[i, j] = len(verts)
            verts.append(tuple(U[j, i]))
        return uid[i, j]

    faces, uvs = [], []
    for j in range(my):
        for i in range(mx):
            c = ((i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1))
            faces.append([tid(*q) for q in c])
            uvs += [uv_rect(r_top, xs[a] / nx, ys[b] / ny) for a, b in c]
            if rings is None or i < rings[0] or i >= mx - rings[1] or j < rings[2] or j >= my - rings[3]:
                c = c[::-1]
                faces.append([bot(*q) for q in c])
                uvs += [uv_rect(r_under, xs[a] / nx, ys[b] / ny) for a, b in c]
    o = new_obj(name, verts, faces)
    o.data.uv_layers.new(name="UVMap").data.foreach_set("uv", np.array(uvs).ravel())
    return o


def finish(o, weighted=False):
    """Triangles and normals as they are exported, so the baked tangents fit."""
    activate(o)
    o.data.polygons.foreach_set("use_smooth", [True] * len(o.data.polygons))
    if weighted:
        m = o.modifiers.new("wn", "WEIGHTED_NORMAL")
        m.keep_sharp, m.weight = True, 80
        bpy.ops.object.modifier_apply(modifier="wn")
    bm = bmesh.new()
    bm.from_mesh(o.data)
    bmesh.ops.triangulate(bm, faces=bm.faces[:])
    bm.to_mesh(o.data)
    bm.free()
    o.data.update()
    return o


# ---------------------------------------------------------------- frame

def islands(o, grain, px, dim=None):
    """One flat UV island for each side of a box-like mesh: (object, faces, u axis, v axis, w, h, end grain)."""
    dim = dim or {}
    groups = {}
    for p in o.data.polygons:
        n = p.normal
        a = max(range(3), key=lambda i: (abs(n[i]) + (0.01 if i != grain else 0)))
        groups.setdefault((a, n[a] > 0), []).append(p.index)
    co = get_co(o)
    out = []
    for (a, pos), fs in groups.items():
        vi = sorted({v for f in fs for v in o.data.polygons[f].vertices})
        ext = co[vi].max(0) - co[vi].min(0)
        rest = [i for i in range(3) if i != a]
        u = grain if grain in rest else max(rest, key=lambda i: ext[i])
        v = next(i for i in rest if i != u)
        s = px * dim.get("+-"[not pos] + "xyz"[a], 1.0)
        out.append(dict(o=o, faces=fs, u=u, v=v, org=co[vi].min(0), w=max(2, ext[u] * s), h=max(2, ext[v] * s), s=s, end=grain == a))
    return out


def pack(isl, regions, pad=3):
    """Shelves, tallest first. Sets each island's pixel rect."""
    shelves = []  # region, y, height, x
    free = [r[1] for r in regions]
    for it in sorted(isl, key=lambda q: -q["h"]):
        w, h = math.ceil(it["w"]) + 2 * pad, math.ceil(it["h"]) + 2 * pad
        for sh in shelves:
            r = regions[sh[0]]
            if sh[2] >= h and sh[3] + w <= r[2]:
                break
        else:
            for ri, r in enumerate(regions):
                if free[ri] + h <= r[3] and r[0] + w <= r[2]:
                    sh = [ri, free[ri], h, r[0]]
                    shelves.append(sh)
                    free[ri] += h
                    break
            else:
                raise RuntimeError("atlas full: %s %dx%d" % (it["o"].name, w, h))
        it["rect"] = (sh[3] + pad, sh[1] + pad, sh[3] + pad + it["w"], sh[1] + pad + it["h"])
        sh[3] += w
    for it in isl:
        o, r = it["o"], it["rect"]
        if not o.data.uv_layers:
            o.data.uv_layers.new(name="UVMap")
        uv = o.data.uv_layers[0].data
        for f in it["faces"]:
            p = o.data.polygons[f]
            for li in p.loop_indices:
                c = o.data.vertices[o.data.loops[li].vertex_index].co
                uv[li].uv = ((r[0] + (c[it["u"]] - it["org"][it["u"]]) * it["s"]) / T, 1 - (r[1] + (c[it["v"]] - it["org"][it["v"]]) * it["s"]) / T)
    return [dict(rect=[round(v, 2) for v in it["rect"]], end=bool(it["end"]), px=it["s"]) for it in isl]


def frame():
    m, B, bv = L.MATTRESS, L.BOX, L.BEVEL
    parts = []  # object, grain axis, faces that are hardly seen

    def add(name, b, grain, dim=None, bevel=bv, keep=None):
        o = box(name, *b, bevel=bevel)
        if keep:
            bm = bmesh.new()
            bm.from_mesh(o.data)
            bmesh.ops.delete(bm, geom=[f for f in bm.faces if not keep(f.normal)], context="FACES")
            bm.to_mesh(o.data)
            bm.free()
        parts.append((o, grain, dim or {}))

    P, bd = L.POST, L.BOARD
    xin = (L.POST_X[0] + P, L.POST_X[1])  # between the posts
    for i, x in enumerate(L.POST_X):
        wall = {"-x": 0.3} if i == 0 else {}
        add(f"post_h{i}", (x, x + P, L.Y_HEAD, L.Y_HEAD + P, 0, L.HEAD_Z), 2, {"-y": 0.3, "-z": 0.3, **wall}, bevel=0.006)
        add(f"post_f{i}", (x, x + P, L.Y_FOOT, L.Y_FOOT + P, 0, L.FOOT_Z), 2, {"-z": 0.3, **wall}, bevel=0.006)
    y0, y1 = L.Y_HEAD + P, L.Y_FOOT
    add("rail_wall", (m[0], m[0] + bd, y0, y1, *L.RAIL_Z), 1, {"-x": 0.25, "+z": 0.25, "+x": 0.5})
    add("rail_room", (m[1] - bd, m[1], y0, y1, *L.RAIL_Z), 1, {"-x": 0.5, "+z": 0.25})
    zs = m[4] - L.SLAT_T
    for i, x in enumerate((m[0] + bd, m[1] - bd - L.LEDGE)):
        add(f"ledge{i}", (x, x + L.LEDGE, y0, y1, zs - L.LEDGE, zs), 1, {"-x": 0.5, "+x": 0.5, "+z": 0.3, "-z": 0.5}, bevel=0, keep=lambda n: abs(n.y) < 0.5 and n.z < 0.5 and n.x * (1 - 2 * i) > -0.5)
    for i in range(L.SLATS):
        y = y0 + 0.04 + (y1 - y0 - 0.08 - L.SLAT_W) * i / (L.SLATS - 1)
        add(f"slat{i}", (m[0] + bd, m[1] - bd, y, y + L.SLAT_W, zs, m[4]), 0, {"+y": 0.6, "-y": 0.6, "-z": 0.6}, bevel=0, keep=lambda n: abs(n.x) < 0.5 and n.z < 0.5)
    yc = L.Y_HEAD + P / 2
    add("head_rail", (xin[0], xin[1], yc - bd / 2, yc + bd / 2, *L.HEAD_RAIL), 0, {"-y": 0.3}, bevel=0.006)
    add("head_low", (xin[0], xin[1], yc - bd / 2, yc + bd / 2, *L.HEAD_LOW), 0, {"-y": 0.3, "-z": 0.5})
    gap = (xin[1] - xin[0] - L.HEAD_SLATS * L.HEAD_SLAT_W) / (L.HEAD_SLATS + 1)
    for i in range(L.HEAD_SLATS):
        x = xin[0] + gap + i * (L.HEAD_SLAT_W + gap)
        add(f"head_slat{i}", (x, x + L.HEAD_SLAT_W, yc - L.HEAD_SLAT_T / 2, yc + L.HEAD_SLAT_T / 2, L.HEAD_LOW[1], L.HEAD_RAIL[0]), 2, {"-y": 0.3}, bevel=0.002, keep=lambda n: abs(n.z) < 0.9)
    yc = L.Y_FOOT + P / 2
    add("foot_board", (xin[0], xin[1], yc - bd / 2, yc + bd / 2, *L.FOOT_BOARD), 0, {"-z": 0.5}, bevel=0.006)
    isl = []
    for o, grain, dim in parts:
        isl += islands(o, grain, L.WOOD_PX, dim)
    rects = pack(isl, L.UV_WOOD)
    return join([p[0] for p in parts], "Bed_Frame"), rects


def mattress():
    x0, x1, y0, y1, z0, z1 = L.MATTRESS
    r, seg = L.MATTRESS_R, 3
    ring = []
    for cx, cy, a0 in ((x1 - r, y1 - r, 0), (x0 + r, y1 - r, 90), (x0 + r, y0 + r, 180), (x1 - r, y0 + r, 270)):
        for k in range(seg + 1):
            a = math.radians(a0 + 90 * k / seg)
            ring.append((cx + r * math.cos(a), cy + r * math.sin(a)))
    n = len(ring)
    verts = [(x, y, z0) for x, y in ring] + [(x, y, z1) for x, y in ring]
    faces = [tuple(range(n - 1, -1, -1)), tuple(range(n, 2 * n))] + [(i, (i + 1) % n, n + (i + 1) % n, n + i) for i in range(n)]
    o = new_obj("Mattress", verts, faces)
    pack(islands(o, None, 150, {"-x": 0.6, "-y": 0.6, "+y": 0.6, "+x": 0.6}), [L.UV_MATTRESS])
    return o


# ---------------------------------------------------------------- baking

def bake_setup():
    sc = bpy.context.scene
    sc.render.engine = "CYCLES"
    sc.cycles.samples = 64
    sc.cycles.use_denoising = False
    sc.world = bpy.data.worlds.new("w")
    sc.world.light_settings.distance = 0.3
    mat = bpy.data.materials.new("bake")
    mat.use_nodes = True
    imgs = {}
    for k in ("normal", "ao"):
        imgs[k] = bpy.data.images.new(k, T, T, float_buffer=True, is_data=True)
        nd = mat.node_tree.nodes.new("ShaderNodeTexImage")
        nd.name, nd.image = k, imgs[k]
    px = np.zeros((T, T, 4), np.float32)
    px[..., :] = (0.5, 0.5, 1, 1)
    imgs["normal"].pixels.foreach_set(px.ravel())
    px[..., :3] = 1
    imgs["ao"].pixels.foreach_set(px.ravel())
    return mat, imgs


def use(mat, obs, key):
    mat.node_tree.nodes.active = mat.node_tree.nodes[key]
    for o in obs:
        if not o.data.materials:
            o.data.materials.append(mat)


def save_px(img, name):
    a = np.zeros(T * T * 4, np.float32)
    img.pixels.foreach_get(a)
    np.save(os.path.join(WORK, name), a.reshape(T, T, 4)[::-1, :, :3])


def geo():
    import json
    bpy.ops.wm.open_mainfile(filepath=os.path.join(WORK, "sim.blend"))
    hi = {k: bpy.data.objects[k + "_hi"] for k in ("Duvet", "Pillow_1", "Pillow_2")}
    d, g = L.DUVET, L.DUVET_GRID
    nx, ny = round((d[1] - d[0]) / g), round((d[3] - d[2]) / g)
    low = {"Duvet": low_cushion("Duvet", hi["Duvet"], nx, ny, *L.DUVET_LOW, L.UV_DUVET, L.UV_DUVET_UNDER, rings=(1, 3, 1, 1), k=4.0)}
    (w, h), g = L.PILLOW, L.PILLOW_GRID
    for i in (0, 1):
        k = f"Pillow_{i + 1}"
        low[k] = low_cushion(k, hi[k], round(w / g), round(h / g), *L.PILLOW_LOW, L.UV_PILLOW[i], L.UV_PILLOW[i + 2], k=2.0)
    fr, rects = frame()
    json.dump(rects, open(os.path.join(WORK, "wood_rects.json"), "w"))
    mt = mattress()
    finish(fr, weighted=True)
    for o in (mt, *low.values()):
        finish(o)
    mat, imgs = bake_setup()
    use(mat, [fr, mt, *low.values(), *hi.values()], "normal")
    for k, lo in low.items():
        for o in bpy.data.objects:
            o.hide_render = o not in (lo, hi[k])
        activate(hi[k])
        lo.select_set(True)
        bpy.context.view_layer.objects.active = lo
        bpy.ops.object.bake(type="NORMAL", use_selected_to_active=True, cage_extrusion=0.015, max_ray_distance=0.05, margin=4, use_clear=False)
    save_px(imgs["normal"], "normal.npy")
    # occlusion on the full cloth, which has the same UVs
    mat.node_tree.nodes.active = mat.node_tree.nodes["ao"]
    src = [fr, mt, *hi.values()]
    for o in bpy.data.objects:
        o.hide_render = o not in src
    activate(src[0])
    for o in src:
        o.select_set(True)
    bpy.ops.object.bake(type="AO", margin=4, use_clear=False)
    save_px(imgs["ao"], "ao.npy")
    for o in hi.values():
        bpy.data.objects.remove(o)
    bed = join([low["Duvet"], mt], "Mattress_Bedding")
    root = link(bpy.data.objects.new("Bed", None))
    root.empty_display_size = 0.2
    obs = [fr, bed, low["Pillow_1"], low["Pillow_2"]]
    for o in obs:
        o.hide_render = False
        o.data.materials.clear()
        o.parent = root
    for o in obs[2:]:
        c = (np.array(extent(o)[0]) + np.array(extent(o)[1])) / 2
        o.data.transform(Matrix.Translation(-Vector(c)))
        o.location = c
    bpy.context.view_layer.update()
    for o in obs:
        o.data.calc_loop_triangles()
        print("TRIS", o.name, len(o.data.loop_triangles))
    print("TRIS total", sum(len(o.data.loop_triangles) for o in obs))
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(WORK, "geo.blend"))


def material():
    mat = bpy.data.materials.new("Bed")
    mat.use_nodes = True
    nt = mat.node_tree
    bsdf = nt.nodes["Principled BSDF"]

    def tex(name, cs):
        nd = nt.nodes.new("ShaderNodeTexImage")
        nd.image = bpy.data.images.load(os.path.join(HERE, "textures", name))
        nd.image.colorspace_settings.name = cs
        return nd

    nt.links.new(tex("bed_basecolor.png", "sRGB").outputs[0], bsdf.inputs["Base Color"])
    orm = tex("bed_orm.png", "Non-Color")
    sep = nt.nodes.new("ShaderNodeSeparateColor")
    nt.links.new(orm.outputs[0], sep.inputs[0])
    nt.links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
    nt.links.new(sep.outputs["Blue"], bsdf.inputs["Metallic"])
    nm = nt.nodes.new("ShaderNodeNormalMap")
    nt.links.new(tex("bed_normal.png", "Non-Color").outputs[0], nm.inputs["Color"])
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
    for o in bpy.data.objects:
        if o.type == "MESH":
            o.data.materials.clear()
            o.data.materials.append(mat)
    bpy.ops.outliner.orphans_purge(do_recursive=True)
    bpy.ops.export_scene.gltf(filepath=os.path.join(HERE, "bed.glb"), export_format="GLB", export_tangents=True,
                              export_animations=False, export_yup=True, export_image_format="AUTO", export_cameras=False, export_lights=False)
    path = os.path.join(HERE, "bed.blend")
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=path)
    bpy.ops.file.make_paths_relative()
    bpy.ops.wm.save_as_mainfile(filepath=path)


{"sim": sim, "geo": geo, "final": final}[STAGE]()
