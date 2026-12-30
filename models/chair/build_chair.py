"""Build the Jetson chair: blender -b -t 5 --python-exit-code 1 -P build_chair.py -- <geo|final> <workdir>"""

import math
import os
import sys

import bmesh
import bpy
import numpy as np

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import layout as L

MODE, WORK = sys.argv[sys.argv.index("--") + 1:][:2]
T = L.TEX


def spline(keys, sub):
    """Centripetal Catmull-Rom through keys, sub points a span."""
    k = np.asarray(keys, float)
    p = np.vstack([2 * k[0] - k[1], k, 2 * k[-1] - k[-2]])
    out = []
    for a in range(len(k) - 1):
        p0, p1, p2, p3 = p[a:a + 4]
        t0 = 0.0
        t1 = t0 + max(np.linalg.norm(p1 - p0), 1e-6) ** 0.5
        t2 = t1 + max(np.linalg.norm(p2 - p1), 1e-6) ** 0.5
        t3 = t2 + max(np.linalg.norm(p3 - p2), 1e-6) ** 0.5
        for t in np.linspace(t1, t2, sub, endpoint=False):
            a1 = (t1 - t) / (t1 - t0) * p0 + (t - t0) / (t1 - t0) * p1
            a2 = (t2 - t) / (t2 - t1) * p1 + (t - t1) / (t2 - t1) * p2
            a3 = (t3 - t) / (t3 - t2) * p2 + (t - t2) / (t3 - t2) * p3
            b1 = (t2 - t) / (t2 - t0) * a1 + (t - t0) / (t2 - t0) * a2
            b2 = (t3 - t) / (t3 - t1) * a2 + (t - t1) / (t3 - t1) * a3
            out.append((t2 - t) / (t2 - t1) * b1 + (t - t1) / (t2 - t1) * b2)
    out.append(k[-1])
    return np.array(out)


def resample(p, n, lengths=None):
    d = np.r_[0, np.cumsum(np.linalg.norm(np.diff(p if lengths is None else lengths, axis=0), axis=1))]
    s = np.linspace(0, d[-1], n)
    return np.stack([np.interp(s, d, p[:, c]) for c in range(p.shape[1])], 1)


def thin(p, deg):
    """Drop points where the path hardly turns."""
    keep = [0]
    for i in range(1, len(p) - 1):
        a, b = p[i] - p[keep[-1]], p[i + 1] - p[i]
        c = np.dot(a, b) / (np.linalg.norm(a) * np.linalg.norm(b))
        if math.degrees(math.acos(max(-1, min(1, c)))) > deg:
            keep.append(i)
    return p[keep + [len(p) - 1]]


def rect_uv(r, u, v):
    """u, v in 0..1 over an atlas rectangle, v from its lower edge."""
    return ((r[0] + u * (r[2] - r[0])) / T, 1 - (r[3] - v * (r[3] - r[1])) / T)


class Part:
    def __init__(self):
        self.v, self.f, self.uv = [], [], []

    def add(self, verts, faces, uvs):
        n = len(self.v)
        self.v += [tuple(map(float, v)) for v in verts]
        self.f += [tuple(n + i for i in f) for f in faces]
        self.uv += uvs

    def grid(self, P, uv, flip=False, wrap=False):
        """P[j][i] points, uv(j, i) with i up to the row's length when it wraps."""
        nj, ni = len(P), len(P[0])
        faces, uvs = [], []
        for j in range(nj - 1):
            for i in range(ni if wrap else ni - 1):
                i2 = (i + 1) % ni
                q = [(j, i), (j, i2), (j + 1, i2), (j + 1, i)]
                c = [uv(j, i), uv(j, i + 1), uv(j + 1, i + 1), uv(j + 1, i)]
                if flip:
                    q, c = q[::-1], c[::-1]
                faces.append(tuple(a * ni + b for a, b in q))
                uvs.append(c)
        self.add([p for row in P for p in row], faces, uvs)

    def sweep(self, path, section, uv, closed=False, caps=False, up=(0, 0, 1)):
        """section(k, frac): (side, up) offsets in the plane across the path."""
        path = np.asarray(path, float)
        n = len(path)
        rings = []
        for k in range(n):
            a = path[(k - 1) % n] if closed or k > 0 else path[k]
            b = path[(k + 1) % n] if closed or k < n - 1 else path[k]
            t = (b - a) / np.linalg.norm(b - a)
            s = np.cross(t, up)
            if np.linalg.norm(s) < 0.2:
                s = np.cross(t, (0, 1, 0))
            s /= np.linalg.norm(s)
            w = np.cross(s, t)
            rings.append([path[k] + s * o[0] + w * o[1] for o in section(k, k / (n - 1))])
        if closed:
            rings.append(rings[0])
        self.grid(rings, uv, wrap=True)
        if caps:
            m = len(rings[0])
            for ring, rev in ((rings[0], False), (rings[-1], True)):
                idx = list(range(m))[::-1] if rev else list(range(m))
                self.add(ring, [tuple(idx)], [[uv(0, i) for i in idx]])

    def lathe(self, prof, sides, r, cap=False, center=(0, 0)):
        """Each profile segment has its own vertices, so the edges between them are sharp."""
        for s in range(len(prof) - 1):
            P = [[(center[0] + rr * math.cos(2 * math.pi * i / sides), center[1] + rr * math.sin(2 * math.pi * i / sides), z)
                  for i in range(sides)] for rr, z in prof[s:s + 2]]
            self.grid(P, lambda j, i, s=s: rect_uv(r, i / sides, (s + j) / (len(prof) - 1)), flip=True, wrap=True)
        if cap:
            rr, z = prof[-1]
            ring = [(center[0] + rr * math.cos(2 * math.pi * i / sides), center[1] + rr * math.sin(2 * math.pi * i / sides), z) for i in range(sides)]
            self.add(ring, [tuple(range(sides))], [[rect_uv(r, 0.5 + 0.4 * math.cos(2 * math.pi * i / sides), 0.5 + 0.4 * math.sin(2 * math.pi * i / sides)) for i in range(sides)]])

    def object(self, name):
        me = bpy.data.meshes.new(name)
        me.from_pydata(self.v, [], self.f)
        uvl = me.uv_layers.new(name="UVMap")
        k = 0
        for c in self.uv:
            for u in c:
                uvl.data[k].uv = u
                k += 1
        bm = bmesh.new()
        bm.from_mesh(me)
        bmesh.ops.triangulate(bm, faces=bm.faces)
        bmesh.ops.dissolve_degenerate(bm, dist=1e-6, edges=bm.edges)
        bm.to_mesh(me)
        bm.free()
        for p in me.polygons:
            p.use_smooth = True
        o = bpy.data.objects.new(name, me)
        bpy.context.scene.collection.objects.link(o)
        return o


def circle(r, n, phase=0.0):
    return [(r * math.cos(2 * math.pi * i / n + phase), r * math.sin(2 * math.pi * i / n + phase)) for i in range(n)]


def grid_normals(P):
    n = np.cross(np.gradient(P, axis=0), np.gradient(P, axis=1))
    return n / np.linalg.norm(n, axis=-1, keepdims=True)


def sling(part):
    keys = np.array([[*c, *e, lift] for c, e, lift in L.ROWS])
    dense = spline(keys, 16)
    R = resample(dense, L.NS + 1, dense[:, :2])
    t = np.linspace(-1, 1, L.NT + 1)
    g = np.abs(t) ** L.BULGE
    P = np.zeros((L.NS + 1, L.NT + 1, 3))
    P[..., 0] = R[:, 2:3] * t
    P[..., 1] = R[:, 0:1] + (R[:, 3:4] - R[:, 0:1]) * g
    P[..., 2] = R[:, 1:2] + (R[:, 4:5] - R[:, 1:2]) * g
    n = grid_normals(P)
    off = np.zeros(P.shape[:2])
    for j in range(L.TUFT_ROWS[0], L.TUFT_ROWS[1]):
        for i in range(2, L.NT - 1):
            if i % 2 == 0 and j % 2 == 0:
                off[j, i] = -L.BUTTON if (i // 2 + j // 2) % 2 == 0 else L.PILLOW
            elif (i + j) % 2 == 1:
                off[j, i] = L.PILLOW * 0.4
    # the padding's sides stand over the tube, rounded, and come down on it
    at = np.abs(t)
    crest = np.where(at < 0.86, np.clip((at - 0.5) / 0.36, 0, 1) ** 2 * (3 - 2 * np.clip((at - 0.5) / 0.36, 0, 1)), 1 - 0.75 * ((at - 0.86) / 0.14) ** 2)
    mid = n[:, L.NT // 2:L.NT // 2 + 1, :]
    front = P + n * off[..., None] + mid * (R[:, 5:6] * crest[None, :])[..., None]
    rows = np.arange(L.NS + 1)[:, None]
    roll = np.clip(1 - rows / 7.0, 0, 1)  # the front roll is as thick at its ends
    thick = L.PAD * (1 - (1 - 0.7 * roll) * np.abs(t)[None, :] ** 4) * np.clip(rows / 7.0, 0.5, 1)
    thick *= np.clip((L.NS - np.arange(L.NS + 1)) / 3.0, 0.3, 1)[:, None]
    back = P - n * (thick + 0.007)[..., None]
    fu = lambda j, i: rect_uv(L.UV_FRONT, i / L.NT, j / L.NS)
    bu = lambda j, i: rect_uv(L.UV_BACK, 1 - i / L.NT, j / L.NS)
    part.grid(front, fu, flip=True)
    part.grid(back, bu)
    # the edge between them, in leather
    rim = [(j, 0) for j in range(L.NS + 1)] + [(L.NS, i) for i in range(1, L.NT + 1)]
    rim += [(j, L.NT) for j in range(L.NS - 1, -1, -1)] + [(0, i) for i in range(L.NT - 1, 0, -1)]
    inner = lambda j, i: rect_uv(L.UV_FRONT, min(max(i / L.NT, 0.012), 0.988), min(max(j / L.NS, 0.006), 0.994))
    part.grid([[front[a] for a in rim], [back[a] for a in rim]], lambda j, i: (fu if j == 0 else inner)(*rim[i % len(rim)]), flip=True, wrap=True)


def tube_path():
    half = spline(L.TUBE, 3)
    right = thin(half, 5.0)
    left = right[::-1] * (-1, 1, 1)
    return np.vstack([left[:-1], right[:-1]])  # closed: both ends are on x = 0


def frame(part):
    path = tube_path()
    d = np.r_[0, np.cumsum(np.linalg.norm(np.diff(np.vstack([path, path[:1]]), axis=0), axis=1))]
    n = len(path)
    rep = round(d[-1] / L.TUBE_REPEAT / 2) * 2
    sec = circle(L.TUBE_R, 6)

    def uv(j, i):
        w = d[j] / d[-1] * rep % 2
        return rect_uv(L.UV_TUBE, 0.02 + 0.96 * (w if w <= 1 else 2 - w), i / 6)

    part.sweep(path, lambda k, f: sec, uv, closed=True)


def flaps(part):
    wing = spline(L.TUBE[7:11], 12)
    for side, r in ((1, L.UV_FLAP[0]), (-1, L.UV_FLAP[1])):
        ys = np.linspace(L.FLAP[0], L.FLAP[1], 8)
        o = np.argsort(wing[:, 1])
        path = np.stack([np.interp(ys, wing[o, 1], wing[o, c]) for c in range(3)], 1) * (side, 1, 1)
        h = L.FLAP[2]
        prof = [(-0.012, 0.017), (0.002, 0.024), (0.016, 0.018), (0.022, 0.0), (0.024, -0.4 * h), (0.023, -0.85 * h),
                (0.019, -h), (0.015, -0.95 * h), (0.013, -0.2 * h)]
        lens = np.r_[0, np.cumsum([math.dist(prof[i], prof[i + 1]) for i in range(len(prof) - 1)])]
        m = len(prof)

        def section(k, f):
            e = 0.75 + 0.25 * min(1, 5 * min(f, 1 - f)) ** 0.5  # ends pulled in a little
            return [(side * a * e, b * e if b > 0 else b * (0.9 + 0.1 * e)) for a, b in prof]

        def uv(j, i):
            return rect_uv(r, 0.03 + 0.94 * j / (len(ys) - 1), 0.97 - 0.94 * (lens[i % m] / lens[-1] if i < m else 1.0))

        part.sweep(path, section, uv, caps=True)


def headrest(part):
    w, h, th, u, off = L.HEAD
    cy, cz = L.back(u, off)
    a = math.radians(L.BACK_ANGLE)
    d = np.array((0, -math.sin(a), math.cos(a)))
    n = np.array((0, math.cos(a), math.sin(a)))
    xs = np.array([-1, -0.94, -0.74, -0.42, 0, 0.42, 0.74, 0.94, 1])
    m = 10
    rings = []
    for x in xs:
        f = max(0.16, (1 - abs(x) ** 3) ** 0.45) * (1 - 0.08 * math.exp(-(x / 0.15) ** 2))
        ring = []
        for i in range(m):
            q = 2 * math.pi * i / m
            c, s = math.cos(q), math.sin(q)
            e = 2 / 2.6
            ring.append(np.array((x * w / 2, cy, cz)) + d * (math.copysign(abs(c) ** e, c) * h / 2 * f) + n * (math.copysign(abs(s) ** e, s) * th / 2 * f))
        rings.append(ring)
    uv = lambda j, i: rect_uv(L.UV_HEAD, 0.03 + 0.94 * j / (len(xs) - 1), 0.02 + 0.96 * i / m)
    part.grid(rings, uv, wrap=True)
    for ring, idx in ((rings[0], list(range(m))[::-1]), (rings[-1], list(range(m)))):
        part.add(ring, [tuple(idx)], [[uv(0 if ring is rings[0] else len(xs) - 1, i) for i in idx]])


def struts(part):
    hub = np.array((0, 0, L.CAP[2] - 0.006))
    sec = circle(L.STRUT_R, 5)
    for sx in (1, -1):
        for e in L.STRUTS:
            end = np.array(e) * (sx, 1, 1)
            mid = np.array((end[0] * 0.55, end[1] * 0.55, hub[2] + 0.022))
            path = spline([hub, mid, end], 3)
            part.sweep(path, lambda k, f: sec, lambda j, i: rect_uv(L.UV_CHROME, 0.1 + 0.8 * i / 5, 0.1 + 0.8 * j / 6))


def swivel(part):
    r0, z0, z1 = L.SLEEVE
    r1, z2, z3 = L.CAP
    part.lathe([(r0, z0), (r0, z1), (r1, z2 + 0.001), (r1, z3 - 0.003), (r1 - 0.004, z3)], 12, L.UV_ALU, cap=True)


def base(part):
    ri, ro = L.RING_R
    part.lathe([(ri, 0.0), (ri, L.RING_T), (ro, L.RING_T), (ro, 0.0)], 32, L.UV_CHROME)
    r, z0, z1 = L.COLUMN
    part.lathe([(r, z0), (r, z1 - 0.004), (r - 0.004, z1)], 12, L.UV_ALU, cap=True)
    part.lathe([(0.016, 0.035), (r, z0)], 12, L.UV_ALU)
    sec = circle(L.ROD_R, 5)
    for q in range(4):
        c, s = math.cos(q * math.pi / 2), math.sin(q * math.pi / 2)
        keys = [(c * rr, s * rr, z) for rr, z in L.ROD]
        part.sweep(spline(keys, 2), lambda k, f: sec, lambda j, i: rect_uv(L.UV_CHROME, 0.1 + 0.8 * i / 5, 0.1 + 0.8 * j / 9), up=(-s, c, 0))


def outward(o):
    """Faces of closed parts out; the builders above are not careful about winding."""
    bm = bmesh.new()
    bm.from_mesh(o.data)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(o.data)
    bm.free()


def weld(o):
    """Join coincident vertices that share a UV chart, so shading is smooth over the seams of each part."""
    bm = bmesh.new()
    bm.from_mesh(o.data)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-6)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(o.data)
    bm.free()


def bake_material(img=None):
    m = bpy.data.materials.new("Chair")
    m.use_nodes = True
    if img:
        t = m.node_tree.nodes.new("ShaderNodeTexImage")
        t.image = img
        m.node_tree.nodes.active = t
    return m


def geo():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    sc = bpy.context.scene
    soft, hard, foot = Part(), Part(), Part()
    sling(soft)
    frame(soft)
    flaps(soft)
    headrest(soft)
    struts(hard)
    swivel(hard)
    base(foot)
    obs = [soft.object("soft"), hard.object("hard"), foot.object("foot")]
    weld(obs[0])
    # the ring and the cylinders keep their sharp edges: only their winding is put right
    for o in obs[1:]:
        outward(o)
    img = bpy.data.images.new("ao", T, T, alpha=False, float_buffer=True)
    img.generated_color = (1, 1, 1, 1)
    mat = bake_material(img)
    for o in obs:
        o.data.materials.append(mat)
    # a floor, so the foot and the underside are shaded as in the room
    me = bpy.data.meshes.new("floor")
    me.from_pydata([(-3, -3, 0), (3, -3, 0), (3, 3, 0), (-3, 3, 0)], [], [(0, 1, 2, 3)])
    fl = bpy.data.objects.new("floor", me)
    sc.collection.objects.link(fl)
    sc.render.engine = "CYCLES"
    sc.cycles.samples = 96
    sc.world = bpy.data.worlds.new("w")
    sc.world.light_settings.distance = 0.35
    sc.render.bake.margin = 6
    for o in obs:
        o.select_set(True)
    bpy.context.view_layer.objects.active = obs[0]
    bpy.ops.object.bake(type="AO", use_clear=False, margin=6)
    px = np.empty(T * T * 4, np.float32)
    img.pixels.foreach_get(px)
    np.save(os.path.join(WORK, "ao.npy"), px.reshape(T, T, 4)[::-1, :, 0])
    bpy.data.objects.remove(fl)
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(WORK, "geo.blend"))


def material():
    m = bpy.data.materials["Chair"]
    nt = m.node_tree
    for n in [n for n in nt.nodes if n.type == "TEX_IMAGE"]:
        nt.nodes.remove(n)
    bsdf = nt.nodes["Principled BSDF"]

    def tex(name, cs):
        t = nt.nodes.new("ShaderNodeTexImage")
        t.image = bpy.data.images.load(os.path.join(HERE, "textures", name))
        t.image.colorspace_settings.name = cs
        return t

    nt.links.new(tex("chair_basecolor.png", "sRGB").outputs[0], bsdf.inputs["Base Color"])
    orm = tex("chair_orm.png", "Non-Color")
    sep = nt.nodes.new("ShaderNodeSeparateColor")
    nt.links.new(orm.outputs[0], sep.inputs[0])
    nt.links.new(sep.outputs[1], bsdf.inputs["Roughness"])
    nt.links.new(sep.outputs[2], bsdf.inputs["Metallic"])
    nm = nt.nodes.new("ShaderNodeNormalMap")
    nt.links.new(tex("chair_normal.png", "Non-Color").outputs[0], nm.inputs["Color"])
    nt.links.new(nm.outputs[0], bsdf.inputs["Normal"])
    g = bpy.data.node_groups.new("glTF Material Output", "ShaderNodeTree")
    g.interface.new_socket("Occlusion", in_out="INPUT", socket_type="NodeSocketFloat")
    gn = nt.nodes.new("ShaderNodeGroup")
    gn.node_tree = g
    nt.links.new(sep.outputs[0], gn.inputs[0])


def final():
    bpy.ops.wm.open_mainfile(filepath=os.path.join(WORK, "geo.blend"))
    sc = bpy.context.scene
    material()
    root = bpy.data.objects.new("Chair", None)
    sc.collection.objects.link(root)
    soft, hard, foot = (bpy.data.objects[n] for n in ("soft", "hard", "foot"))
    bpy.ops.object.select_all(action="DESELECT")
    soft.select_set(True)
    hard.select_set(True)
    bpy.context.view_layer.objects.active = soft
    bpy.ops.object.join()
    soft.name = soft.data.name = "Chair_Seat"
    foot.name = foot.data.name = "Chair_Foot"
    soft.parent = foot.parent = root
    bpy.ops.object.select_all(action="SELECT")
    bpy.ops.export_scene.gltf(filepath=os.path.join(HERE, "chair.glb"), export_format="GLB", export_tangents=True,
                              export_animations=False, export_yup=True, export_image_format="AUTO", export_cameras=False, export_lights=False)
    for i in bpy.data.images:
        if i.filepath:
            i.filepath = bpy.path.relpath(i.filepath, start=HERE)
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(HERE, "chair.blend"))


{"geo": geo, "final": final}[MODE]()
