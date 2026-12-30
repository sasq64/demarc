"""Build the wall lamp. Run through build.sh:
  blender -b -t 5 --python-exit-code 1 -P build_walllamp.py -- geo|final <workdir>"""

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
MATS = "enamel white zinc black cord bulb".split()
M = {n: i for i, n in enumerate(MATS)}
AO = 512


def part(verts, faces, mat, sharp=40):
    me = bpy.data.meshes.new("part")
    me.from_pydata([tuple(v) for v in verts], [], faces)
    for n in MATS:
        me.materials.append(bpy.data.materials.get(n) or bpy.data.materials.new(n))
    ids = [M[m] for m in mat] if isinstance(mat, (list, tuple)) else [M[mat]] * len(faces)
    me.polygons.foreach_set("material_index", ids)
    me.polygons.foreach_set("use_smooth", [True] * len(faces))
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


def along(p0, p1):
    """A frame with Z from p0 to p1."""
    p0, p1 = Vector(p0), Vector(p1)
    return Matrix.Translation(p0) @ (p1 - p0).to_track_quat("Z", "Y").to_matrix().to_4x4(), (p1 - p0).length


def lathe(prof, mat, n, xf, sharp=40):
    """Turn (r, h) points about Z. `mat` may list one name per profile span."""
    vs, rings = [], []
    for r, h in prof:
        if r < 1e-6:
            rings.append([len(vs)])
            vs.append((0, 0, h))
        else:
            rings.append(list(range(len(vs), len(vs) + n)))
            vs += [(r * math.cos(2 * math.pi * i / n), r * math.sin(2 * math.pi * i / n), h) for i in range(n)]
    fs, ms = [], []
    for i in range(len(prof) - 1):
        a, b = rings[i], rings[i + 1]
        for k in range(n):
            j = (k + 1) % n
            if len(a) == 1:
                fs.append((a[0], b[k], b[j]))
            elif len(b) == 1:
                fs.append((a[k], a[j], b[0]))
            else:
                fs.append((a[k], a[j], b[j], b[k]))
            ms.append(mat[i] if isinstance(mat, (list, tuple)) else mat)
    return part([xf @ Vector(v) for v in vs], fs, ms, sharp)


def cyl(p0, p1, r, n, mat, sharp=50, r1=None, cap0=True, cap1=True):
    xf, l = along(p0, p1)
    return lathe([(0, 0)] * cap0 + [(r, 0), (r if r1 is None else r1, l)] + [(0, l)] * cap1, mat, n, xf, sharp)


def box(b, mat):
    x0, x1, y0, y1, z0, z1 = b
    vs = [(x, y, z) for z in (z0, z1) for y in (y0, y1) for x in (x0, x1)]
    fs = [(0, 1, 3, 2), (4, 5, 7, 6), (0, 1, 5, 4), (2, 3, 7, 6), (0, 2, 6, 4), (1, 3, 7, 5)]
    return part(vs, fs, mat)


def tube(pts, r, n, mat, sharp=80):
    pts = [Vector(p) for p in pts]
    rings, nrm = [], Vector((1, 0, 0))
    for i, p in enumerate(pts):
        t = (pts[min(i + 1, len(pts) - 1)] - pts[max(i - 1, 0)]).normalized()
        nrm = (nrm - t * nrm.dot(t)).normalized()
        bi = t.cross(nrm)
        rings.append([p + r * (math.cos(2 * math.pi * k / n) * nrm + math.sin(2 * math.pi * k / n) * bi) for k in range(n)])
    vs = [p for ring in rings for p in ring]
    m = len(rings)
    fs = [(i * n + k, i * n + (k + 1) % n, (i + 1) * n + (k + 1) % n, (i + 1) * n + k) for i in range(m - 1) for k in range(n)]
    return part(vs, fs, mat, sharp)


def body():
    J = Vector(L.JOINT)
    yup, _ = along((0, 0, 0), (0, 1, 0))
    obs = [lathe(L.PLATE, "enamel", 24, yup, 30)]
    # two screws on the plate
    for s in (-1, 1):
        obs.append(cyl((s * 27, 15.5, 0), (s * 27, 17.3, 0), 3.2, 6, "zinc", 100, r1=2.4, cap0=False))
    # the swing arm: a barrel on the plate, a bent tube out of its top and a stay from under it
    py, (br, bh), az = L.PIVOT_Y, L.BARREL, L.ARM_Z
    obs.append(cyl((0, 16, 0), (0, py - br + 2, 0), 8, 8, "enamel", cap0=False, cap1=False))
    obs.append(cyl((0, py, -bh), (0, py, bh), br, 12, "enamel"))
    bend = [(0, py + 12 * (1 - math.cos(t)), az - 12 + 12 * math.sin(t)) for t in (0, math.pi / 6, math.pi / 3, math.pi / 2)]
    obs.append(tube([(0, py, bh - 1)] + bend + [(0, L.JOINT[1] - L.KNUCKLE[0] + 2, az)], L.ARM_R, 8, "zinc", 40))
    obs.append(tube([(0, py, 1 - bh), (0, py, -bh - 7), (0, py + 5, -bh - 13), (0, L.STAY_AT, az - 2)], L.STAY_R, 6, "zinc", 40))
    kr, kw = L.KNUCKLE
    obs.append(cyl(J - Vector((kw, 0, 0)), J + Vector((kw, 0, 0)), kr, 12, "zinc"))
    obs.append(cyl(J + Vector((kw, 0, 0)), J + Vector((kw + 9, 0, 0)), 7, 8, "black", r1=6))
    # the shade
    R, T, w = L.SH_RIM, L.SH_LEN, L.SH_WALL
    c0, c1, cd = L.SH_CAP
    top = Vector(L.on_axis(0))
    xf, _ = along(top, L.on_axis(T))
    k = (R - c1) / (T - cd)
    prof = [(0, 0), (c0, 0), (c1, cd), (R, T), (R - w, T), (c1 - w + k * 2, cd + 2), (0, cd + 2)]
    obs.append(lathe(prof, ["enamel"] * 3 + ["white"] * 3, 40, xf, 35))
    obs.append(cyl(J, top + Vector(L.axis()) * 0.5, 8.5, 10, "zinc", cap0=False, cap1=False))
    obs.append(cyl(L.on_axis(cd + 2), L.on_axis(46), 16, 10, "white", cap0=False))
    # cord and switch
    y, r = L.CORD_Y, L.CORD_R
    obs.append(tube([(0, 9, -38), (0, 5, -45), (0, y, -54), (0, y, -75), (0, y, L.SWITCH[5] + 1)], r, 5, "cord"))
    obs.append(tube([(0, y, L.SWITCH[4] + 1), (0, y, L.CORD_END)], r, 5, "cord"))
    v = [(0, 0, 0)] + [(r * math.cos(2 * math.pi * i / 5), r * math.sin(2 * math.pi * i / 5), 0) for i in range(5)]
    obs.append(part([Vector(p) + Vector((0, y, L.CORD_END)) for p in v], [(0, i + 1, (i + 1) % 5 + 1) for i in range(5)], "cord"))
    obs.append(box(L.SWITCH, "cord"))
    obs.append(box(L.ROCKER, "black"))
    return join(obs, "WallLamp")


def bulb():
    r = L.BULB_R
    prof = [(13.5, -34), (15, -27), (21, -17), (26.5, -8.5), (r, 0), (28, 10.5), (22.5, 20), (13, 27), (0, r)]
    ob = lathe(prof, "bulb", 20, along((0, 0, 0), L.axis())[0], 180)
    ob.name = ob.data.name = "WallLamp_Glow"
    return ob


def unwrap(obs):
    bpy.ops.object.select_all(action="DESELECT")
    for o in obs:
        o.select_set(True)
        o.data.uv_layers.new(name="UVMap")
    bpy.context.view_layer.objects.active = obs[0]
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.smart_project(angle_limit=math.radians(66), island_margin=0.0, scale_to_bounds=False)
    bpy.ops.uv.select_all(action="SELECT")
    bpy.ops.uv.average_islands_scale()
    bpy.ops.object.mode_set(mode="OBJECT")
    f = {"enamel": 1.0, "white": 0.8, "zinc": 0.8, "black": 0.7, "cord": 0.6, "bulb": 0.6}
    for o in obs:
        me = o.data
        uv = np.zeros(len(me.loops) * 2)
        me.uv_layers["UVMap"].data.foreach_get("uv", uv)
        uv = uv.reshape(-1, 2)
        for p in me.polygons:
            for li in p.loop_indices:
                uv[li] *= f[MATS[p.material_index]]
        me.uv_layers["UVMap"].data.foreach_set("uv", uv.ravel())
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.select_all(action="SELECT")
    bpy.ops.uv.pack_islands(rotate=True, rotate_method="AXIS_ALIGNED", scale=True, margin_method="FRACTION", margin=0.006, shape_method="CONCAVE")
    bpy.ops.object.mode_set(mode="OBJECT")


def dump(obs):
    """Triangles in UV space, with positions in mm, for make_textures.py."""
    out = {k: [] for k in ("uv", "pos", "mat", "obj")}
    for oi, o in enumerate(obs):
        me = o.data
        me.calc_loop_triangles()
        co = np.zeros(len(me.vertices) * 3)
        me.vertices.foreach_get("co", co)
        co = co.reshape(-1, 3) * 1000
        uv = np.zeros(len(me.loops) * 2)
        me.uv_layers["UVMap"].data.foreach_get("uv", uv)
        uv = uv.reshape(-1, 2)
        for t in me.loop_triangles:
            out["uv"].append(uv[list(t.loops)])
            out["pos"].append(co[list(t.vertices)])
            out["mat"].append(t.material_index)
            out["obj"].append(oi)
    np.savez(os.path.join(WORK, "tris.npz"), mats=MATS, **{k: np.array(v) for k, v in out.items()})
    return len(out["mat"])


def bake_ao(o, hide):
    """Occlusion of the body alone: the bulb is lit from inside and is left white."""
    sc = bpy.context.scene
    hide.hide_render = True
    img = bpy.data.images.new("ao", AO, AO, float_buffer=True)
    mat = bpy.data.materials.new("ao")
    mat.use_nodes = True
    nd = mat.node_tree.nodes.new("ShaderNodeTexImage")
    nd.image = img
    mat.node_tree.nodes.active = nd
    d = o.copy()
    d.data = o.data.copy()
    sc.collection.objects.link(d)
    o.hide_render = True
    d.data.materials.clear()
    d.data.materials.append(mat)
    d.data.polygons.foreach_set("material_index", [0] * len(d.data.polygons))
    sc.render.engine = "CYCLES"
    sc.cycles.samples = 128
    sc.world = sc.world or bpy.data.worlds.new("w")
    sc.world.light_settings.distance = 0.12
    bpy.ops.object.select_all(action="DESELECT")
    d.select_set(True)
    bpy.context.view_layer.objects.active = d
    bpy.ops.object.bake(type="AO", margin=4)
    a = np.zeros(AO * AO * 4, np.float32)
    img.pixels.foreach_get(a)
    np.save(os.path.join(WORK, "ao.npy"), a.reshape(AO, AO, 4)[..., 0])
    bpy.data.objects.remove(d)
    o.hide_render = hide.hide_render = False


def geo():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.scene.unit_settings.system = "METRIC"
    b, g = body(), bulb()
    for o in (b, g):
        o.data.transform(Matrix.Scale(0.001, 4))
    g.parent = b
    g.location = Vector(L.light()[0]) / 1000
    unwrap([b, g])
    bpy.context.view_layer.update()
    print("TRIS", dump([b, g]))
    bake_ao(b, g)
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(WORK, "geo.blend"))


def material():
    mat = bpy.data.materials.new("WallLamp")
    mat.use_nodes = True
    nt = mat.node_tree
    bsdf = nt.nodes["Principled BSDF"]

    def tex(name, cs):
        nd = nt.nodes.new("ShaderNodeTexImage")
        nd.image = bpy.data.images.load(os.path.join(HERE, "textures", name))
        nd.image.colorspace_settings.name = cs
        return nd

    nt.links.new(tex("walllamp_basecolor.png", "sRGB").outputs[0], bsdf.inputs["Base Color"])
    orm = tex("walllamp_orm.png", "Non-Color")
    sep = nt.nodes.new("ShaderNodeSeparateColor")
    nt.links.new(orm.outputs[0], sep.inputs[0])
    nt.links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
    nt.links.new(sep.outputs["Blue"], bsdf.inputs["Metallic"])
    nm = nt.nodes.new("ShaderNodeNormalMap")
    nt.links.new(tex("walllamp_normal.png", "Non-Color").outputs[0], nm.inputs["Color"])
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
        o.data.materials.clear()
        o.data.materials.append(mat)
        o.data.polygons.foreach_set("material_index", [0] * len(o.data.polygons))
        bm = bmesh.new()
        bm.from_mesh(o.data)
        bmesh.ops.triangulate(bm, faces=bm.faces)
        bm.to_mesh(o.data)
        bm.free()
    bpy.ops.outliner.orphans_purge(do_recursive=True)
    bpy.ops.export_scene.gltf(filepath=os.path.join(HERE, "walllamp.glb"), export_format="GLB", export_tangents=True,
                              export_animations=False, export_yup=True, export_image_format="AUTO", export_cameras=False, export_lights=False)
    path = os.path.join(HERE, "walllamp.blend")
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=path)
    bpy.ops.file.make_paths_relative()
    bpy.ops.wm.save_as_mainfile(filepath=path)


{"geo": geo, "final": final}[STAGE]()
