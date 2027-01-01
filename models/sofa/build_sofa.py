"""Build the corduroy sofa: blender -b -t 5 --python-exit-code 1 -P build_sofa.py -- <geo|final> <workdir>"""

import json
import math
import os
import sys

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import layout as L

MODE, WORK = sys.argv[sys.argv.index("--") + 1:][:2]
T = L.TEX
rng = np.random.default_rng(L.JITTER)


class Chart:
    """A rectangle of the atlas: u across the wales at `du` pixels a metre, v along them at `dv`."""

    def __init__(self, name, dv, kind="cloth", du=None):
        self.name, self.kind, self.dv, self.du = name, kind, dv, du or L.DU
        self.quads, self.pipes = [], []  # (piece, points, uv in metres), ((u, v), (u, v))

    def box(self):
        uv = np.array([c for _, _, q in self.quads for c in q])
        return uv.min(0), uv.max(0)


CHARTS = []


def chart(*a, **k):
    CHARTS.append(Chart(*a, **k))
    return CHARTS[-1]


class Piece:
    """One closed or open shell, welded by itself."""

    n = 0

    def __init__(self, matrix=None):
        self.m = matrix or Matrix()
        self.id = Piece.n
        Piece.n += 1

    def quad(self, ch, pts, uvs, out):
        pts = [np.asarray(p, float) for p in pts]
        nrm = np.cross(pts[1] - pts[0], pts[2] - pts[0]) + np.cross(pts[2] - pts[0], pts[-1] - pts[0])
        if np.dot(nrm, out) < 0:
            pts, uvs = pts[::-1], uvs[::-1]
        ch.quads.append((self.id, [tuple(self.m @ Vector(p)) for p in pts], [tuple(u) for u in uvs]))

    def grid(self, ch, P, UV, out):
        """P[j][i] points and UV[j][i] metres; out(centre) says which way a face looks."""
        for j in range(len(P) - 1):
            for i in range(len(P[0]) - 1):
                q = [P[j][i], P[j][i + 1], P[j + 1][i + 1], P[j + 1][i]]
                u = [UV[j][i], UV[j][i + 1], UV[j + 1][i + 1], UV[j + 1][i]]
                self.quad(ch, q, u, out(np.mean(q, axis=0)))


def nodes(h, r, inner, fil):
    """Where the grid lines of a rounded box lie along one axis: the flat part and the two halves of the roundovers."""
    e = [h - r + r * math.tan(math.radians(45.0 * k / fil)) for k in range(1, fil + 1)]
    flat = list(np.linspace(-(h - r), h - r, inner + 1))
    return [-x for x in e[::-1]] + flat + e


def rbox(piece, half, r, inner, faces, fil=2, deform=None):
    """A box with every edge rounded by r, as a cube of grids. faces: {'+z': (chart, uv(dx, dy, dz))}, uv over
    the face's developed coordinates. Returns each face's uv box."""
    half = np.asarray(half, float)
    ax = [nodes(half[a], r, inner[a], fil) for a in range(3)]
    dev = lambda s, a: math.copysign(half[a] - r + r * math.atan(max(abs(s) - (half[a] - r), 0) / r), s) if abs(s) > half[a] - r else s
    boxes = {}
    for key, (ch, uvf) in faces.items():
        n = "xyz".index(key[1])
        s = 1.0 if key[0] == "+" else -1.0
        i, j = [a for a in range(3) if a != n]
        P, UV = [], []
        for b in ax[j]:
            rowp, rowu = [], []
            for a in ax[i]:
                p = np.zeros(3)
                p[i], p[j], p[n] = a, b, s * half[n]
                core = np.clip(p, -(half - r), half - r)
                d = p - core
                q = core + r * d / np.linalg.norm(d)
                rowp.append(deform(q) if deform else q)
                rowu.append(uvf(dev(p[0], 0), dev(p[1], 1), dev(p[2], 2)))
            P.append(rowp)
            UV.append(rowu)
        o = np.zeros(3)
        o[n] = s
        piece.grid(ch, P, UV, lambda c, o=o: o)
        u = np.array(UV).reshape(-1, 2)
        boxes[key] = (*u.min(0), *u.max(0))
    return boxes


def outline(ch, b):
    u0, v0, u1, v1 = b
    ch.pipes += [((u0, v0), (u1, v0)), ((u1, v0), (u1, v1)), ((u1, v1), (u0, v1)), ((u0, v1), (u0, v0))]


def ext(h, r):
    return h - r + r * math.pi / 4


def seat_cushion(k):
    a = (L.INNER * 2 / 3 - L.GAP) / 2
    b = (L.SEAT_Y[1] - L.SEAT_Y[0]) / 2
    c = L.SEAT_T / 2
    r = L.SEAT_R
    crown = L.SEAT_CROWN * rng.uniform(0.85, 1.15)
    m = Matrix.Translation(((k - 1) * L.INNER * 2 / 3, (L.SEAT_Y[0] + L.SEAT_Y[1]) / 2 + L.SEAT_FRONT_BULGE, L.SEAT_Z - c))
    m = m @ Matrix.Rotation(math.radians(rng.uniform(-0.6, 0.6)), 4, "Z") @ Matrix.Rotation(math.radians(rng.uniform(-0.5, 0.5)), 4, "Y")
    ey, ez = ext(b, r), ext(c, r)

    def deform(q):
        u, v, w = q[0] / a, q[1] / b, q[2] / c
        up, front = max(w, 0.0), max(-v, 0.0) ** 2
        q = q.copy()
        q[0] *= 1 - L.SEAT_BARREL * v * v
        q[1] *= 1 - L.SEAT_BARREL * u * u
        # the filling stands up in the middle and is lower at the seams; the front edge stays at SEAT_Z
        q[2] += up * (crown * (1 - u * u) * (1 - v * v) ** 1.5 - 0.008 * u * u * v * v)
        q[1] -= L.SEAT_FRONT_BULGE * front * (1 - u * u) * (1 - w * w)
        return q

    p = Piece(m)
    strip = chart(f"seat{k}", 380)
    sides = [chart(f"seat{k}_side{s}", 230) for s in "ab"]
    bx = rbox(p, (a, b, c), r, (5, 5, 1), {
        "+z": (strip, lambda x, y, z: (x, -y)),
        "-y": (strip, lambda x, y, z: (x, ey + ez - z)),
        "-x": (sides[0], lambda x, y, z: (y, z)),
        "+x": (sides[1], lambda x, y, z: (y, z)),
    }, fil=3, deform=deform)
    outline(strip, bx["+z"])
    outline(strip, bx["-y"])
    outline(sides[0], bx["-x"])
    outline(sides[1], bx["+x"])


def back_cushion(k):
    a = (L.INNER * 2 / 3 - L.GAP) / 2
    b, c, r = L.BACK_T / 2, L.BACK_HEIGHT / 2, L.BACK_R
    crown = L.BACK_CROWN * rng.uniform(0.8, 1.2)
    lean = math.radians(L.BACK_LEAN + rng.uniform(-1.2, 1.2))
    m = Matrix.Translation(((k - 1) * L.INNER * 2 / 3, L.BACK_AT[0], L.BACK_AT[1])) @ Matrix.Rotation(-lean, 4, "X")
    m = m @ Matrix.Rotation(math.radians(rng.uniform(-1.0, 1.0)), 4, "Y")
    ey, ez = ext(b, r), ext(c, r)

    def deform(q):
        u, v, w = q[0] / a, q[1] / b, q[2] / c
        q = q.copy()
        q[0] *= 1 - L.BACK_BARREL * w * w
        q[2] *= 1 - L.BACK_BARREL * u * u * (1.0 if w > 0 else 0.4)
        q[1] *= 1 - L.BACK_SLUMP * w  # thicker at the foot, where the filling settles
        q[1] -= crown * max(-v, 0.0) * (1 - u * u) * (1 - w * w)
        q[2] += 0.008 * max(w, 0.0) * (1 - u * u) * (1 - v * v)
        return q

    p = Piece(m)
    strip = chart(f"back{k}", 420)
    sides = [chart(f"back{k}_side{s}", 260) for s in "ab"]
    bx = rbox(p, (a, b, c), r, (5, 1, 3), {
        "-y": (strip, lambda x, y, z: (x, z)),
        "+z": (strip, lambda x, y, z: (x, ez + ey + y)),
        "+y": (chart(f"back{k}_rear", 150), lambda x, y, z: (x, z)),
        "-x": (sides[0], lambda x, y, z: (y, z)),
        "+x": (sides[1], lambda x, y, z: (y, z)),
    }, fil=3, deform=deform)
    outline(strip, bx["-y"])
    outline(strip, bx["+z"])
    outline(sides[0], bx["-x"])
    outline(sides[1], bx["+x"])


def arm_section():
    r, zc = L.ARM_ROLL
    a0 = L.ARM_ROLL_FROM
    arc = [(r * math.cos(math.radians(a)), zc + r * math.sin(math.radians(a))) for a in np.linspace(a0, 180 - a0, L.ARM_ROLL_STEPS)]
    return np.array([*L.ARM_SLAB[0], *arc, *L.ARM_SLAB[1]])


def arm(side):
    sec = arm_section()
    n = len(sec)
    tan = np.gradient(sec, axis=0)
    nrm = np.stack([-tan[:, 1], tan[:, 0]], 1)
    nrm /= np.linalg.norm(nrm, axis=1, keepdims=True)
    nrm[[0, -1], 1] = 0  # the foot stays on the body's underside
    arcs = np.r_[0, np.cumsum(np.linalg.norm(np.diff(sec, axis=0), axis=1))]
    r, y0, y1 = L.ARM_END_R, *L.ARM_Y
    xc = side * (L.W / 2 - L.ARM_W / 2)
    rings = []  # y, inset, u
    st = L.ARM_END_STEPS
    for k in range(st + 1):
        q = math.pi / 2 * (1 - k / st)
        rings.append((y0 + r * (1 - math.sin(q)), r * (1 - math.cos(q)), r * (math.pi / 2 - q)))
    straight = y1 - y0 - 2 * r
    for k in range(st + 1):
        q = math.pi / 2 * k / st
        rings.append((y1 - r * (1 - math.sin(q)), r * (1 - math.cos(q)), r * math.pi / 2 + straight + r * q))
    p = Piece()
    ch = chart(f"arm{'ab'[side > 0]}", 330)
    P, UV = [], []
    for y, inset, u in rings:
        s = sec - nrm * inset
        P.append([(xc + side * a, y, z) for a, z in s])
        UV.append([(u, v) for v in arcs])
    p.grid(ch, P, UV, lambda c: c - np.array((xc, c[1], L.ARM_ROLL[1] if c[2] > 0.41 else 0.30)))
    ch.pipes += [((rings[0][2], 0), (rings[0][2], arcs[-1])), ((rings[-1][2], 0), (rings[-1][2], arcs[-1]))]
    for ring, out, name, dv in ((P[0], (0, -1, 0), "front", 700), (P[-1], (0, 1, 0), "rear", 300)):
        cap = chart(f"arm{'ab'[side > 0]}_{name}", dv)
        uv = [(q[0], q[2]) for q in ring]
        for i in range(n // 2 - 1):
            idx = (i, i + 1, n - 2 - i, n - 1 - i)
            p.quad(cap, [ring[a] for a in idx], [uv[a] for a in idx], out)
        if n % 2:
            i = n // 2 - 1
            p.quad(cap, [ring[i], ring[i + 1], ring[i + 2]], [uv[i], uv[i + 1], uv[i + 2]], out)
        cap.pipes += [(uv[i], uv[i + 1]) for i in range(n - 1)]


def body():
    (y0, y1), (z0, z1), r = L.RAIL
    p = Piece(Matrix.Translation((0, (y0 + y1) / 2, (z0 + z1) / 2)))
    front, deck = chart("rail", 380), chart("deck", 70)
    rbox(p, (L.INNER + 0.03, (y1 - y0) / 2, (z1 - z0) / 2), r, (6, 2, 1), {
        "-y": (front, lambda x, y, z: (x, z)),
        "+z": (deck, lambda x, y, z: (x, y)),
    })
    (y0, y1), (z0, z1), r = L.BACK
    p = Piece(Matrix.Translation((0, (y0 + y1) / 2, (z0 + z1) / 2)))
    hy, hz = (y1 - y0) / 2, (z1 - z0) / 2
    ey, ez = ext(hy, r), ext(hz, r)
    top, rear, inner = chart("back_top", 300), chart("back_rear", 170), chart("back_front", 60)
    bx = rbox(p, (L.INNER + 0.03, hy, hz), r, (6, 1, 2), {
        "+z": (top, lambda x, y, z: (x, y)),
        "+y": (rear, lambda x, y, z: (x, z)),
        "-y": (inner, lambda x, y, z: (x, z)),
        "-x": (chart("back_end_a", 300), lambda x, y, z: (y, z)),
        "+x": (chart("back_end_b", 300), lambda x, y, z: (y, z)),
    })
    top.pipes.append(((bx["+z"][0], bx["+z"][3]), (bx["+z"][2], bx["+z"][3])))
    # the underside, seen only from the floor
    p = Piece()
    x, ya, yb, z = L.W / 2 - 0.012, L.ARM_Y[0] + 0.012, L.ARM_Y[1] - 0.012, L.BODY_Z + 0.001
    p.quad(chart("under", 40, du=200), [(-x, ya, z), (x, ya, z), (x, yb, z), (-x, yb, z)], [(-x, ya), (x, ya), (x, yb), (-x, yb)], (0, 0, -1))


def plinth():
    sx, fy, by = L.PLINTH_IN
    hx, y0, y1 = L.W / 2 - sx, -L.D / 2 + fy, L.D / 2 - by
    h = L.PLINTH_H / 2
    p = Piece(Matrix.Translation((0, (y0 + y1) / 2, h)))
    ch = [chart(f"plinth{i}", L.WOOD_DU, "wood", L.WOOD_DU) for i in range(4)]
    r = L.PLINTH_R
    # only the upright corners are rounded: the box is taller than the plinth and cut at its height
    keep = lambda q: np.array((q[0], q[1], np.clip(q[2], -h, h)))
    rbox(p, (hx, (y1 - y0) / 2, h + r), r, (4, 2, 1), {
        "-y": (ch[0], lambda x, y, z: (x, z)),
        "+y": (ch[1], lambda x, y, z: (x, z)),
        "-x": (ch[2], lambda x, y, z: (y, z)),
        "+x": (ch[3], lambda x, y, z: (y, z)),
    }, fil=1, deform=keep)


def pack():
    """Shelves, tallest first; the cloth's dv shrinks until all of it fits."""
    pad = L.PAD
    f = 1.0
    while True:
        sizes = []
        for c in CHARTS:
            lo, hi = c.box()
            dv = c.dv * (f if c.kind == "cloth" else 1.0)
            sizes.append((math.ceil((hi[0] - lo[0]) * c.du) + 2 * pad, math.ceil((hi[1] - lo[1]) * dv) + 2 * pad, dv, lo))
        order = sorted(range(len(CHARTS)), key=lambda i: -sizes[i][1])
        x = y = row = 0
        place = {}
        for i in order:
            w, h = sizes[i][:2]
            assert w <= T, (CHARTS[i].name, w)
            if x + w > T:
                x, y, row = 0, y + row, 0
            place[i] = (x, y)
            x += w
            row = max(row, h)
        if y + row <= T:
            break
        f *= 0.96
    print(f"atlas: dv x {f:.2f}, {y + row} of {T} rows")
    for i, c in enumerate(CHARTS):
        w, h, dv, lo = sizes[i]
        c.rect = (place[i][0], place[i][1], w, h)
        c.to_px = lambda u, v, o=place[i], lo=lo, du=c.du, dv=dv: (o[0] + pad + (u - lo[0]) * du, o[1] + pad + (v - lo[1]) * dv)
        c.dv_used = dv


def mesh_objects():
    obs = []
    for pid in range(Piece.n):
        v, f, uv = [], [], []
        for c in CHARTS:
            for p, pts, uvs in c.quads:
                if p != pid:
                    continue
                f.append(tuple(range(len(v), len(v) + len(pts))))
                v += pts
                for u in uvs:
                    x, y = c.to_px(*u)
                    uv.append((x / T, 1 - y / T))
        me = bpy.data.meshes.new(f"piece{pid}")
        me.from_pydata(v, [], f)
        layer = me.uv_layers.new(name="UVMap")
        layer.data.foreach_set("uv", [a for u in uv for a in u])
        bm = bmesh.new()
        bm.from_mesh(me)
        bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)
        bmesh.ops.triangulate(bm, faces=bm.faces)
        bmesh.ops.dissolve_degenerate(bm, dist=1e-6, edges=bm.edges)
        bm.to_mesh(me)
        bm.free()
        for p in me.polygons:
            p.use_smooth = True
        o = bpy.data.objects.new(me.name, me)
        bpy.context.scene.collection.objects.link(o)
        obs.append(o)
    return obs


def geo():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    sc = bpy.context.scene
    for k in range(3):
        seat_cushion(k)
    for k in range(3):
        back_cushion(k)
    arm(-1)
    arm(1)
    body()
    plinth()
    pack()
    obs = mesh_objects()
    pipes = []
    for c in CHARTS:
        for a, b in c.pipes:
            (xa, ya), (xb, yb) = c.to_px(*a), c.to_px(*b)
            d = math.hypot(xb - xa, yb - ya) or 1
            # a line along u is as wide as dv makes it
            wide = L.PIPING * (abs(xb - xa) / d * c.dv_used + abs(yb - ya) / d * c.du)
            pipes.append((xa, ya, xb, yb, wide))
    json.dump({"charts": [{"name": c.name, "kind": c.kind, "rect": c.rect, "dv": c.dv_used} for c in CHARTS], "pipes": pipes},
              open(os.path.join(WORK, "charts.json"), "w"))
    img = bpy.data.images.new("ao", T, T, alpha=False, float_buffer=True)
    img.generated_color = (1, 1, 1, 1)
    mat = bpy.data.materials.new("Sofa")
    mat.use_nodes = True
    t = mat.node_tree.nodes.new("ShaderNodeTexImage")
    t.image = img
    mat.node_tree.nodes.active = t
    for o in obs:
        o.data.materials.append(mat)
    me = bpy.data.meshes.new("floor")
    me.from_pydata([(-4, -4, 0), (4, -4, 0), (4, 4, 0), (-4, 4, 0)], [], [(0, 1, 2, 3)])
    fl = bpy.data.objects.new("floor", me)
    sc.collection.objects.link(fl)
    sc.render.engine = "CYCLES"
    sc.cycles.samples = int(os.environ.get("AO_SAMPLES", 128))
    sc.world = bpy.data.worlds.new("w")
    sc.world.light_settings.distance = 0.5
    for o in obs:
        o.select_set(True)
    bpy.context.view_layer.objects.active = obs[0]
    bpy.ops.object.bake(type="AO", use_clear=False, margin=4)
    px = np.empty(T * T * 4, np.float32)
    img.pixels.foreach_get(px)
    np.save(os.path.join(WORK, "ao.npy"), px.reshape(T, T, 4)[::-1, :, 0])
    bpy.data.objects.remove(fl)
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(WORK, "geo.blend"))


def material():
    m = bpy.data.materials["Sofa"]
    nt = m.node_tree
    for n in [n for n in nt.nodes if n.type == "TEX_IMAGE"]:
        nt.nodes.remove(n)
    bsdf = nt.nodes["Principled BSDF"]

    def tex(name, cs):
        t = nt.nodes.new("ShaderNodeTexImage")
        t.image = bpy.data.images.load(os.path.join(HERE, "textures", name))
        t.image.colorspace_settings.name = cs
        return t

    nt.links.new(tex("sofa_basecolor.png", "sRGB").outputs[0], bsdf.inputs["Base Color"])
    orm = tex("sofa_orm.png", "Non-Color")
    sep = nt.nodes.new("ShaderNodeSeparateColor")
    nt.links.new(orm.outputs[0], sep.inputs[0])
    nt.links.new(sep.outputs[1], bsdf.inputs["Roughness"])
    nt.links.new(sep.outputs[2], bsdf.inputs["Metallic"])
    nm = nt.nodes.new("ShaderNodeNormalMap")
    nt.links.new(tex("sofa_normal.png", "Non-Color").outputs[0], nm.inputs["Color"])
    nt.links.new(nm.outputs[0], bsdf.inputs["Normal"])
    g = bpy.data.node_groups.new("glTF Material Output", "ShaderNodeTree")
    g.interface.new_socket("Occlusion", in_out="INPUT", socket_type="NodeSocketFloat")
    gn = nt.nodes.new("ShaderNodeGroup")
    gn.node_tree = g
    nt.links.new(sep.outputs[0], gn.inputs[0])


def final():
    bpy.ops.wm.open_mainfile(filepath=os.path.join(WORK, "geo.blend"))
    material()
    obs = [o for o in bpy.data.objects if o.type == "MESH"]
    bpy.ops.object.select_all(action="DESELECT")
    for o in obs:
        o.select_set(True)
    bpy.context.view_layer.objects.active = obs[0]
    bpy.ops.object.join()
    o = bpy.context.view_layer.objects.active
    o.name = o.data.name = "Sofa"
    bpy.ops.object.select_all(action="SELECT")
    bpy.ops.export_scene.gltf(filepath=os.path.join(HERE, "sofa.glb"), export_format="GLB", export_tangents=True,
                              export_animations=False, export_yup=True, export_image_format="AUTO", export_cameras=False, export_lights=False)
    for i in bpy.data.images:
        if i.filepath:
            i.filepath = bpy.path.relpath(i.filepath, start=HERE)
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(HERE, "sofa.blend"))


{"geo": geo, "final": final}[MODE]()
