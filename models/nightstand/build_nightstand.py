"""Build the nightstand. Run through build.sh:
  blender -b --python-exit-code 1 -P build_nightstand.py -- geo|final <workdir>"""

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
RECTS, _ = L.pack()
DIRS = {"x-": (-1, 0, 0), "x+": (1, 0, 0), "y-": (0, -1, 0), "y+": (0, 1, 0), "z-": (0, 0, -1), "z+": (0, 0, 1)}
NODES = ["Nightstand", "Drawer_1", "Drawer_2", "Drawer_3"]


class Part:
    def __init__(s):
        s.bm = bmesh.new()
        s.uv = s.bm.loops.layers.uv.new("UVMap")
        s.soft = s.bm.faces.layers.int.new("soft")

    def face(s, pts, uvs, out=None, ref=None, soft=0):
        """A face with its normal along `out`, or away from the point `ref`."""
        vs = [s.bm.verts.new(p) for p in pts]
        f = s.bm.faces.new(vs)
        f.normal_update()
        c = f.calc_center_median()
        d = Vector(out) if out else c - Vector(ref)
        if f.normal.dot(d) < 0:
            f.normal_flip()
        for l in f.loops:
            l[s.uv].uv = uvs[vs.index(l.vert)]
        f[s.soft] = soft
        return f

    def board(s, name, box, bevel, cls):
        bm = bmesh.new()
        bmesh.ops.create_cube(bm, size=1.0)
        lo, hi = Vector(box[0::2]), Vector(box[1::2])
        for v in bm.verts:
            v.co = Vector([(lo[i] + hi[i]) / 2 + v.co[i] * (hi[i] - lo[i]) for i in range(3)])
        if bevel:
            bmesh.ops.bevel(bm, geom=bm.edges[:], offset=bevel, segments=2, profile=0.5, affect="EDGES", clamp_overlap=True)
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        assert sum(f.calc_center_median().dot(f.normal) - (lo + hi).dot(f.normal) / 2 for f in bm.faces) > 0, name
        for f in bm.faces:
            n = f.normal
            if any(n.dot(DIRS[k]) > 0.999 for k in DIRS if k not in cls):
                continue
            k = max(cls, key=lambda k: n.dot(DIRS[k]))
            i, j = L.AXES[k[0]]
            r = RECTS[name, k]
            pts = [l.vert.co.copy() for l in f.loops]
            s.face(pts, [r.uv(p[i] - lo[i], p[j] - lo[j]) for p in pts], out=n)
        bm.free()

    def finish(s, name, origin=(0, 0, 0)):
        bm = s.bm
        bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=0.01)
        for e in bm.edges:
            if len(e.link_faces) == 2:
                a, c = (f[s.soft] for f in e.link_faces)
                soft = a and a == c
                e.smooth = e.calc_face_angle(0) < math.radians(80 if soft else 40)
        bmesh.ops.triangulate(bm, faces=bm.faces)
        me = bpy.data.meshes.new(name)
        bm.to_mesh(me)
        bm.free()
        me.polygons.foreach_set("use_smooth", [True] * len(me.polygons))
        o = Vector(origin) * 0.001
        me.transform(Matrix.Translation(-o) @ Matrix.Scale(0.001, 4))
        ob = bpy.data.objects.new(name, me)
        bpy.context.collection.objects.link(ob)
        ob.location = o
        return ob


def carcass():
    p = Part()
    prof = L.profile()
    rings = [L.ring(i, r) for i, _, r in prof]
    s, t = L.sweep_uv()
    r = RECTS["Shell", "sweep"]
    n = len(rings[0])
    for i in range(len(prof) - 1):
        for j in range(n):
            k = (j + 1) % n
            a, b = rings[i][j], rings[i][k]
            if i == L.OPEN_STEP and a[1] < 0 and abs(a[0] + L.OPEN_X) < 1e-6 and abs(b[0] - L.OPEN_X) < 1e-6:
                continue
            c, d = rings[i + 1][k], rings[i + 1][j]
            z0, z1 = prof[i][1], prof[i + 1][1]
            pts = [(*a, z0), (*b, z0), (*c, z1), (*d, z1)]
            p.bm.faces.new  # winding below: along the ring, then up
            vs = [p.bm.verts.new(q) for q in pts]
            f = p.bm.faces.new(vs)
            for l, uv in zip(f.loops, [r.uv(s[j], t[i]), r.uv(s[j + 1], t[i]), r.uv(s[j + 1], t[i + 1]), r.uv(s[j], t[i + 1])]):
                l[p.uv].uv = uv
    r = RECTS["Shell", "cap"]
    pts = [(x, y, L.H) for x, y in rings[-1]]
    p.face(pts, [r.uv(x + L.W / 2, y + L.D / 2) for x, y, _ in pts], out=(0, 0, 1))
    x, y0, y1, z0, z1 = L.OPEN_X, L.FRONT, L.IN_BACK, L.ZO0, L.ZO1
    for key, pts, out in (("x-", [(-x, y0, z0), (-x, y1, z0), (-x, y1, z1), (-x, y0, z1)], (1, 0, 0)),
                          ("x+", [(x, y0, z0), (x, y1, z0), (x, y1, z1), (x, y0, z1)], (-1, 0, 0)),
                          ("z-", [(-x, y0, z0), (x, y0, z0), (x, y1, z0), (-x, y1, z0)], (0, 0, 1)),
                          ("z+", [(-x, y0, z1), (x, y0, z1), (x, y1, z1), (-x, y1, z1)], (0, 0, -1)),
                          ("y+", [(-x, y1, z0), (x, y1, z0), (x, y1, z1), (-x, y1, z1)], (0, -1, 0))):
        r = RECTS["In", key]
        i, j = L.AXES[key[0]]
        lo = (-x, y0, z0)
        p.face(pts, [r.uv(q[i] - lo[i], q[j] - lo[j]) for q in pts], out=out)
    ob = p.finish("Nightstand")
    return ob


def drawer(i):
    p = Part()
    n = i + 1
    top, flat, bottom = L.DRAWERS[i]
    for name, node, box, bevel, cls in L.boards():
        if node == "Drawer_%d" % n:
            p.board(name, box, bevel, cls)
    if flat > bottom:
        prof, end = L.band_profile(), L.band_profile(0.45)
        t = L.lengths(prof)
        r = RECTS["Band_%d" % n, "p"]
        x = L.FRONT_W / 2
        xs = [-x, -x + L.BEAD_END, x - L.BEAD_END, x]
        P = lambda m, k: (xs[m], L.FACE + (prof if 0 < m < 3 else end)[k][0], flat - prof[k][1])
        ref = (0, L.FACE + L.FRONT_T, flat - 16)
        for k in range(len(prof) - 1):
            for m in range(3):
                p.face([P(m, k), P(m + 1, k), P(m + 1, k + 1), P(m, k + 1)],
                       [r.uv(xs[m] + x, t[k]), r.uv(xs[m + 1] + x, t[k]), r.uv(xs[m + 1] + x, t[k + 1]), r.uv(xs[m] + x, t[k + 1])],
                       ref=ref, soft=1 + k // L.BEAD_SEG if k < len(prof) - 2 else 0)
        for m, sx in ((0, -1), (3, 1)):
            pts = [P(m, k) for k in range(len(prof))] + [(sx * x, L.FACE + L.FRONT_T, flat)]
            p.face(pts, [r.uv(x, t[-1] - 3)] * len(pts), out=(sx, 0, 0))
    # the handle: a neck and a flap
    zt = top - L.HANDLE_TOP
    rs, rt, ru = (RECTS["Handle_%d" % n, k] for k in "stu")
    X, LEN = L.HANDLE_X, L.HANDLE_L

    def F(u, v, w):
        x, o, d = L.flap(u, v, w)
        return (x, L.FACE - o, zt - d)

    rings = [(w, L.flap_outline(i)) for w, i in L.FLAP_RINGS]
    ref = F(0, LEN / 2, L.HANDLE_T / 2)
    grow = lambda q, k: (q[0] * k, LEN / 2 + (q[1] - LEN / 2) * k)
    us = lambda q: rs.uv(q[0] + X + 4, LEN + 4 - q[1])
    ut = lambda q: rt.uv(q[0] + X + 6, LEN + 6 - q[1])
    for m, (ua, ub) in enumerate(((us, us), (lambda q: ut(grow(q, 1.15)), ut), (ut, ut))):
        (w0, o0), (w1, o1) = rings[m], rings[m + 1]
        cnt = len(o0)
        for k in range(cnt):
            k1 = (k + 1) % cnt
            p.face([F(*o0[k], w0), F(*o0[k1], w0), F(*o1[k1], w1), F(*o1[k], w1)], [ua(o0[k]), ua(o0[k1]), ub(o1[k1]), ub(o1[k])], ref=ref, soft=1)
    for (w, o), uvf in ((rings[0], us), (rings[3], ut)):
        p.face([F(*q, w) for q in o], [uvf(q) for q in o], ref=ref, soft=1)
    nx, no, nz = L.NECK_X, L.NECK_OUT, L.NECK_Z
    y0, y1, z0, z1 = L.FACE, L.FACE - no, zt - nz, zt
    for pts, uvs, out in (([(-nx, y0, z1), (nx, y0, z1), (nx, y1, z1), (-nx, y1, z1)], [(0, 0), (2 * nx, 0), (2 * nx, 12), (0, 12)], (0, 0, 1)),
                          ([(-nx, y0, z0), (nx, y0, z0), (nx, y1, z0), (-nx, y1, z0)], [(0, 13), (2 * nx, 13), (2 * nx, 25), (0, 25)], (0, 0, -1)),
                          ([(-nx, y0, z0), (-nx, y1, z0), (-nx, y1, z1), (-nx, y0, z1)], [(0, 26), (10, 26), (10, 36), (0, 36)], (-1, 0, 0)),
                          ([(nx, y0, z0), (nx, y1, z0), (nx, y1, z1), (nx, y0, z1)], [(11, 26), (21, 26), (21, 36), (11, 36)], (1, 0, 0)),
                          ([(-nx, y1, z0), (nx, y1, z0), (nx, y1, z1), (-nx, y1, z1)], [(22, 26), (30, 26), (30, 36), (22, 36)], (0, -1, 0))):
        p.face(pts, [ru.uv(*q) for q in uvs], out=out)
    if i == 0:
        x, y0, y1, z0, z1 = L.label_quad()
        r = RECTS["Label", "x+"]
        p.face([(x, y0, z0), (x, y1, z0), (x, y1, z1), (x, y0, z1)], [r.uv(0, 0), r.uv(L.LABEL, 0), r.uv(L.LABEL, L.LABEL), r.uv(0, L.LABEL)], out=(1, 0, 0))
    return p.finish("Drawer_%d" % n, L.origin(i))


def bake_ao(obs, shifts, out):
    """Occlusion of the nodes as one mesh, each moved by its shift."""
    sc = bpy.context.scene
    bpy.ops.object.select_all(action="DESELECT")
    copies = []
    for o, d in zip(obs, shifts):
        c = o.copy()
        c.data = o.data.copy()
        sc.collection.objects.link(c)
        c.location = o.location + Vector(d)
        c.select_set(True)
        copies.append(c)
    for o in obs:
        o.hide_render = True
    ob = bpy.context.view_layer.objects.active = copies[0]
    bpy.ops.object.join()
    img = bpy.data.images.new("ao", L.SIZE, L.SIZE, float_buffer=True)
    mat = bpy.data.materials.new("ao")
    mat.use_nodes = True
    nd = mat.node_tree.nodes.new("ShaderNodeTexImage")
    nd.image = img
    mat.node_tree.nodes.active = nd
    ob.data.materials.append(mat)
    sc.render.engine = "CYCLES"
    sc.cycles.samples = 96
    sc.world = sc.world or bpy.data.worlds.new("w")
    sc.world.light_settings.distance = 0.3
    sc.render.bake.margin = 4
    bpy.ops.object.bake(type="AO")
    a = np.zeros(L.SIZE * L.SIZE * 4, np.float32)
    img.pixels.foreach_get(a)
    np.save(os.path.join(WORK, out), a.reshape(L.SIZE, L.SIZE, 4)[..., 0])
    bpy.data.images.remove(img)
    bpy.data.objects.remove(ob)
    for o in obs:
        o.hide_render = False


def geo():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.scene.unit_settings.system = "METRIC"
    obs = [carcass()] + [drawer(i) for i in range(3)]
    for o in obs:
        bpy.ops.object.select_all(action="DESELECT")
        o.select_set(True)
        bpy.context.view_layer.objects.active = o
        m = o.modifiers.new("wn", "WEIGHTED_NORMAL")
        m.keep_sharp, m.weight = True, 100
        bpy.ops.object.modifier_apply(modifier="wn")
        print("TRIS", o.name, len(o.data.polygons))
    print("TRIS all", sum(len(o.data.polygons) for o in obs))
    bake_ao(obs, [(0, 0, 0)] * 4, "ao_shut.npy")
    bake_ao(obs, [(3 * k, 0, 0) for k in range(4)], "ao_apart.npy")
    for o in obs[1:]:
        o.parent = obs[0]
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(WORK, "geo.blend"))


def material():
    mat = bpy.data.materials.new("Nightstand")
    mat.use_nodes = True
    nt = mat.node_tree
    bsdf = nt.nodes["Principled BSDF"]

    def tex(name, cs):
        nd = nt.nodes.new("ShaderNodeTexImage")
        nd.image = bpy.data.images.load(os.path.join(HERE, "textures", name))
        nd.image.colorspace_settings.name = cs
        return nd

    nt.links.new(tex("nightstand_basecolor.png", "sRGB").outputs[0], bsdf.inputs["Base Color"])
    orm = tex("nightstand_orm.png", "Non-Color")
    sep = nt.nodes.new("ShaderNodeSeparateColor")
    nt.links.new(orm.outputs[0], sep.inputs[0])
    nt.links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
    nt.links.new(sep.outputs["Blue"], bsdf.inputs["Metallic"])
    nm = nt.nodes.new("ShaderNodeNormalMap")
    nt.links.new(tex("nightstand_normal.png", "Non-Color").outputs[0], nm.inputs["Color"])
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
    for n in NODES:
        o = bpy.data.objects[n]
        o.data.materials.clear()
        o.data.materials.append(mat)
    bpy.ops.outliner.orphans_purge(do_recursive=True)
    bpy.ops.export_scene.gltf(filepath=os.path.join(HERE, "nightstand.glb"), export_format="GLB", export_tangents=True,
                              export_animations=False, export_yup=True, export_image_format="AUTO", export_cameras=False, export_lights=False)
    path = os.path.join(HERE, "nightstand.blend")
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=path)
    bpy.ops.file.make_paths_relative()
    bpy.ops.wm.save_as_mainfile(filepath=path)


{"geo": geo, "final": final}[STAGE]()
